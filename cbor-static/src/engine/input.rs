use core::mem::MaybeUninit;

use super::StrictOps;
use crate::error::ErrorKind;
use crate::wire::{Header, header_len, parse};

#[derive(Clone, Debug)]
pub struct Input<'a> {
    bytes: &'a [u8],
    pub at: usize,
}

/// A header split across chunks: at most 9 bytes.
pub struct Carry {
    bytes: [MaybeUninit<u8>; 9],
    len: u8,
}

impl<'a> Input<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or(&[])
    }

    /// The next of a payload's `left` bytes, as many as this chunk holds.
    ///
    /// # Errors
    /// [`ErrorKind::UnexpectedEnd`] in a one-shot build, whose only chunk holds too few, all taken.
    pub fn take_segment(&mut self, left: u64) -> Result<&'a [u8], ErrorKind> {
        let segment = self.take(left);
        if cfg!(cbor_static_oneshot) && u64::try_from(segment.len()).unwrap_or(u64::MAX) < left {
            Err(ErrorKind::UnexpectedEnd)
        } else {
            Ok(segment)
        }
    }

    pub fn take(&mut self, max: u64) -> &'a [u8] {
        let rest = self.rest();
        let taken = rest
            .get(..usize::try_from(max).map_or(rest.len(), |m| m.min(rest.len())))
            .unwrap_or(&[]);
        self.at += taken.len();
        taken
    }

    /// Exactly `len` bytes, or `None` while this chunk holds fewer.
    pub fn take_exact(&mut self, len: usize) -> Option<&'a [u8]> {
        let taken = self.rest().get(..len)?;
        self.at += taken.len();
        Some(taken)
    }

    /// The head at the cursor, taken whole, or `None` while this chunk ends inside it.
    ///
    /// # Errors
    /// [`ErrorKind::NotWellFormed`] for a head RFC 8949 reserves.
    pub fn take_head(&mut self) -> Result<Option<Header>, ErrorKind> {
        let Some(&initial) = self.rest().first() else {
            return Ok(None);
        };
        self.take_exact(header_len(initial)?).map(parse).transpose()
    }

    /// `len` bytes from `start`, which may lie before the cursor.
    pub fn span(&self, start: usize, len: usize) -> Option<&'a [u8]> {
        self.bytes.get(start..start.checked_add(len)?)
    }

    pub fn take_rest(&mut self) -> &'a [u8] {
        let rest = self.rest();
        self.at += rest.len();
        rest
    }
}

/// The header `bytes` hold, unless `Strict` rejects it.
fn admitted(bytes: &[u8], strict: Option<&'static StrictOps>) -> Result<Option<Header>, ErrorKind> {
    strict
        .map_or_else(|| parse(bytes), |strict| (strict.head)(bytes))
        .map(Some)
}

impl Carry {
    pub const fn new() -> Self {
        Self {
            bytes: [MaybeUninit::uninit(); 9],
            len: 0,
        }
    }

    /// The next item's initial byte, without taking it.
    pub fn initial(&self, input: &Input) -> Option<u8> {
        match self.len {
            0 => input.rest().first().copied(),
            _ => Some(unsafe { self.bytes[0].assume_init() }),
        }
    }

    /// The next header, or `None` until the chunks supplied so far complete one; under `Strict`,
    /// only one its head check admits.
    #[inline(never)]
    pub fn header(
        &mut self,
        input: &mut Input,
        strict: Option<&'static StrictOps>,
    ) -> Result<Option<Header>, ErrorKind> {
        if cfg!(cbor_static_oneshot) || self.len == 0 {
            let Some(&initial) = input.rest().first() else {
                return Ok(None);
            };
            return match input.take_exact(header_len(initial)?) {
                Some(bytes) => admitted(bytes, strict),
                None if cfg!(cbor_static_oneshot) => Err(ErrorKind::UnexpectedEnd),
                None => {
                    self.stash(input.take_rest());
                    Ok(None)
                }
            };
        }
        let need = header_len(unsafe { self.bytes[0].assume_init() })?;
        self.stash(input.take(u64::try_from(need - usize::from(self.len)).unwrap_or(0)));
        if usize::from(self.len) < need {
            return Ok(None);
        }
        self.len = 0;
        admitted(
            unsafe { self.bytes.get(..need).unwrap_or(&[]).assume_init_ref() },
            strict,
        )
    }

    /// Gives back the header just read, `len` bytes that a chunk boundary split, so the next read
    /// returns it again.
    pub fn restore(&mut self, len: usize) {
        self.len = u8::try_from(len).unwrap_or(0);
    }

    fn stash(&mut self, bytes: &[u8]) {
        let start = usize::from(self.len);
        let copied = self
            .bytes
            .iter_mut()
            .skip(start)
            .zip(bytes)
            .map(|(d, s)| d.write(*s))
            .count();
        self.len = u8::try_from(start + copied).unwrap_or(u8::MAX);
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    #[rstest]
    #[case::none_left(0, &[])]
    #[case::fewer_than_the_chunk(2, &[1, 2])]
    #[case::the_whole_chunk(3, &[1, 2, 3])]
    fn a_segment_is_what_is_left_of_a_payload_the_chunk_holds(
        #[case] left: u64,
        #[case] segment: &[u8],
    ) {
        use super::Input;

        let mut input = Input::new(&[1, 2, 3]);
        assert_eq!(input.take_segment(left), Ok(segment));
        assert_eq!(input.at, segment.len());
    }
}
