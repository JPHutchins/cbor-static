use core::mem::MaybeUninit;

use super::encode::DeterministicOps;
use crate::scalar::Encoded;
use crate::wire::{Head, Major};

/// The bytes of heads `Pending` holds.
pub const CAPACITY: usize = 18;

/// Bytes produced for one item and not yet written: up to two heads plus a borrowed tail.
pub struct Pending {
    buf: [MaybeUninit<u8>; CAPACITY],
    at: u8,
    len: u8,
    tail: *const u8,
    tail_len: usize,
    deterministic: Option<&'static DeterministicOps>,
}

impl Pending {
    pub(crate) const fn new(deterministic: Option<&'static DeterministicOps>) -> Self {
        Self {
            buf: [MaybeUninit::uninit(); CAPACITY],
            at: 0,
            len: 0,
            tail: core::ptr::NonNull::dangling().as_ptr(),
            tail_len: 0,
            deterministic,
        }
    }

    /// The deterministic encoding the root selects, if any (D-11b).
    pub(crate) const fn deterministic(&self) -> Option<&'static DeterministicOps> {
        self.deterministic
    }

    pub fn head(&mut self, major: Major, arg: u64) {
        self.bytes(Head::new(major, arg).as_bytes());
    }

    #[expect(
        clippy::inline_always,
        reason = "each scalar's arm folds at compile time, or every firmware links the float arm"
    )]
    #[inline(always)]
    pub fn scalar(&mut self, value: Encoded) {
        match value {
            Encoded::Head(major, arg) => self.head(major, arg),
            Encoded::Float(shortest) => self.float(shortest),
        }
    }

    pub fn float(&mut self, shortest: (u8, u64)) {
        match self.deterministic {
            Some(deterministic) => (deterministic.float)(self, shortest),
            None => self.bytes(Head::float(shortest).as_bytes()),
        }
    }

    pub fn bytes(&mut self, src: &[u8]) {
        let start = usize::from(self.len);
        let copied = self
            .buf
            .iter_mut()
            .skip(start)
            .zip(src)
            .map(|(d, s)| d.write(*s))
            .count();
        debug_assert_eq!(copied, src.len(), "an item overflows Pending");
        self.len = u8::try_from(start + copied).unwrap_or(u8::MAX);
    }

    pub(crate) fn tail(&mut self, src: &[u8]) {
        debug_assert_eq!(self.tail_len, 0, "an item replaces a pending tail");
        self.tail = src.as_ptr();
        self.tail_len = src.len();
    }

    /// Where the bytes produced next will start, for [`Self::since`].
    pub(crate) const fn written(&self) -> u8 {
        self.len
    }

    /// The bytes produced since `mark`, which [`Self::written`] gave, and not yet drained.
    pub(crate) fn since(&self, mark: u8) -> &[u8] {
        unsafe {
            self.buf
                .get(usize::from(mark.max(self.at))..usize::from(self.len))
                .unwrap_or(&[])
                .assume_init_ref()
        }
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.at == self.len && self.tail_len == 0
    }

    fn remaining(&self) -> usize {
        usize::from(self.len - self.at) + self.tail_len
    }

    /// Moves as much as fits into `out`; `oneshot` builds move all or nothing.
    #[inline(never)]
    pub(crate) fn drain(&mut self, out: &mut [u8]) -> usize {
        if cfg!(cbor_static_oneshot) && out.len() < self.remaining() {
            return 0;
        }
        self.take(out)
    }

    /// The next byte, in every build: a key comparison reads two encodings a byte at a time.
    #[cfg(any(feature = "heapless", feature = "alloc"))]
    pub(crate) fn pop(&mut self) -> Option<u8> {
        let mut one = [0];
        (self.take(&mut one) == 1)
            .then(|| one.first().copied())
            .flatten()
    }

    /// Moves as much as fits into `out`.
    fn take(&mut self, out: &mut [u8]) -> usize {
        let head = unsafe {
            self.buf
                .get(usize::from(self.at)..usize::from(self.len))
                .unwrap_or(&[])
                .assume_init_ref()
        };
        let head_written = out.iter_mut().zip(head).map(|(d, s)| *d = *s).count();
        self.at += u8::try_from(head_written).unwrap_or(0);
        let tail = unsafe { core::slice::from_raw_parts(self.tail, self.tail_len) };
        let tail_written = out.get_mut(head_written..).map_or(0, |rest| {
            rest.iter_mut().zip(tail).map(|(d, s)| *d = *s).count()
        });
        self.tail = self.tail.wrapping_add(tail_written);
        self.tail_len -= tail_written;
        if self.is_empty() {
            self.at = 0;
            self.len = 0;
        }
        head_written + tail_written
    }
}

#[cfg(test)]
mod tests {
    use super::Pending;
    use crate::wire::Major;

    fn after_two_heads() -> (Pending, u8) {
        let mut pending = Pending::new(None);
        pending.head(Major::Uint, 1);
        let mark = pending.written();
        pending.head(Major::Tag, 61);
        (pending, mark)
    }

    #[test]
    fn since_a_mark_is_what_was_produced_after_it() {
        let (pending, mark) = after_two_heads();
        assert_eq!(pending.since(mark), [0xd8, 61]);
    }

    #[test]
    fn since_a_drained_mark_is_only_what_is_left() {
        let (mut pending, mark) = after_two_heads();
        pending.drain(&mut [0; 2]);
        assert_eq!(pending.since(mark), [61]);
    }
}
