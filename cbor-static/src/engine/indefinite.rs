//! The indefinite-length encoder: an [`Encoder`]'s definite output, each definite map and array head
//! rewritten as an indefinite one and closed by a break where its last item ends. Strings and tags
//! pass through; a byte string's contents are never parsed.

use core::mem::MaybeUninit;

use super::{Encoder, Progress};
use crate::error::{Error, ErrorKind};
use crate::schema::Encode;
use crate::sizes::SCRATCH;
use crate::wire::{INDEFINITE, Major};

/// A resumable encoder of the indefinite-length form, whose definite source is an [`Encoder`].
pub(crate) struct IndefiniteEncoder<'v, T: Encode> {
    definite: Encoder<'v, T>,
    room: Room<T::Stack>,
    transcoder: Transcoder,
}

impl<'v, T: Encode> IndefiniteEncoder<'v, T> {
    pub(crate) fn new(value: &'v T) -> Self {
        const {
            assert!(
                (T::MAX_DEPTH + RAW_NESTING) * size_of::<u64>() <= size_of::<Room<T::Stack>>(),
                "cbor-static: a type's stack leaves no counter for each of its levels"
            );
        };
        Self {
            definite: Encoder::new(value),
            room: Room {
                _frames: MaybeUninit::uninit(),
                _raw: [MaybeUninit::uninit(); RAW_NESTING],
            },
            transcoder: Transcoder::new(),
        }
    }

    /// Writes as much as fits into `out`.
    pub(crate) fn resume(&mut self, out: &mut [u8]) -> Result<Progress, Error> {
        self.transcoder.resume(
            &mut |chunk| self.definite.resume(chunk),
            counters(&mut self.room, T::MAX_DEPTH + RAW_NESTING),
            out,
        )
    }
}

/// The maps and arrays a raw item's bytes may nest beyond the depth its type declares: a raw view
/// declares none.
const RAW_NESTING: usize = 8;

/// The room for the open containers' counters: one in each frame of the type's stack, which is
/// wider than a counter, and those for raw contents after them.
#[repr(C)]
struct Room<S> {
    _frames: MaybeUninit<S>,
    _raw: [MaybeUninit<u64>; RAW_NESTING],
}

/// The first `count` counters of `room`, which [`IndefiniteEncoder::new`] checks it holds.
fn counters<S>(room: &mut Room<S>, count: usize) -> &mut [MaybeUninit<u64>] {
    unsafe { core::slice::from_raw_parts_mut(core::ptr::from_mut(room).cast(), count) }
}

const BREAK: u8 = (Major::Simple as u8) << 5 | INDEFINITE;
/// A counter that no item ends: an indefinite-length item's, closed by its own break.
const UNCOUNTED: u64 = u64::MAX;
const ARRAY: u8 = Major::Array as u8;
const MAP: u8 = Major::Map as u8;
const BYTES: u8 = Major::Bytes as u8;
const TEXT: u8 = Major::Text as u8;
const TAG: u8 = Major::Tag as u8;
const SIMPLE: u8 = Major::Simple as u8;

type Definite<'d> = dyn FnMut(&mut [u8]) -> Result<Progress, Error> + 'd;

/// Whether the encoder has more of the definite encoding to give.
#[derive(Clone, Copy)]
enum Source {
    Open,
    Ended,
    Failed(Error),
}

/// Where the next definite byte falls within a head.
#[derive(Clone, Copy)]
enum Head {
    Initial,
    Argument { major: u8, left: u8, arg: u64 },
}

/// The definite encoding's bytes not yet re-formed, and where the re-forming stands.
struct Transcoder {
    scratch: [u8; SCRATCH],
    at: usize,
    len: usize,
    source: Source,
    taken: usize,
    depth: usize,
    head: Head,
    string: u64,
    breaks: usize,
    offset: usize,
}

impl Transcoder {
    const fn new() -> Self {
        Self {
            scratch: [0; SCRATCH],
            at: 0,
            len: 0,
            source: Source::Open,
            taken: 0,
            depth: 0,
            head: Head::Initial,
            string: 0,
            breaks: 0,
            offset: 0,
        }
    }

    #[inline(never)]
    fn resume(
        &mut self,
        definite: &mut Definite<'_>,
        open: &mut [MaybeUninit<u64>],
        out: &mut [u8],
    ) -> Result<Progress, Error> {
        let mut written = 0;
        loop {
            if self.breaks == 0 && self.at == self.len {
                match self.source {
                    Source::Open => self.refill(definite),
                    Source::Ended => return Ok(Progress::Done(written)),
                    Source::Failed(error) => {
                        return Err(Error {
                            offset: u32::try_from(self.offset).unwrap_or(u32::MAX),
                            ..error
                        });
                    }
                }
                continue;
            }
            let Some(slot) = out.get_mut(written) else {
                return Ok(Progress::NeedSpace(written));
            };
            let byte = if self.breaks > 0 {
                self.breaks -= 1;
                Some(BREAK)
            } else {
                let byte = self.scratch.get(self.at).copied().unwrap_or(BREAK);
                self.at += 1;
                match self.step(byte, open) {
                    Ok(byte) => byte,
                    Err(kind) => {
                        self.failed(Error::new(kind, 0, self.offset));
                        continue;
                    }
                }
            };
            if let Some(byte) = byte {
                *slot = byte;
                written += 1;
                self.offset += 1;
            }
        }
    }

    /// Re-forms nothing more: every later resume reports `error`.
    fn failed(&mut self, error: Error) {
        (self.at, self.len, self.breaks, self.source) = (0, 0, 0, Source::Failed(error));
    }

    /// Takes the encoder's next bytes into the scratch: on its error, those it wrote before it, which
    /// the error's offset counts, so that the error stands where they end.
    fn refill(&mut self, definite: &mut Definite<'_>) {
        let (filled, source) = match definite(&mut self.scratch) {
            Ok(Progress::NeedSpace(0)) => (
                0,
                Source::Failed(Error::new(ErrorKind::BufferTooSmall, 0, 0)),
            ),
            Ok(Progress::NeedSpace(filled)) => (filled, Source::Open),
            Ok(Progress::Done(filled)) => (filled, Source::Ended),
            Err(error) => (
                usize::try_from(error.offset)
                    .unwrap_or(usize::MAX)
                    .saturating_sub(self.taken)
                    .min(SCRATCH),
                Source::Failed(error),
            ),
        };
        (self.at, self.len, self.source) = (0, filled, source);
        self.taken += filled;
    }

    /// Takes one byte of the definite encoding, returning the byte it writes in its place, if any.
    fn step(&mut self, byte: u8, open: &mut [MaybeUninit<u64>]) -> Result<Option<u8>, ErrorKind> {
        if self.string > 0 {
            self.string -= 1;
            if self.string == 0 {
                self.ended_item(open);
            }
            return Ok(Some(byte));
        }
        match self.head {
            Head::Argument { major, left, arg } => {
                let arg = arg << 8 | u64::from(byte);
                self.head = if left == 1 {
                    self.headed(major, arg, open)?;
                    Head::Initial
                } else {
                    Head::Argument {
                        major,
                        left: left - 1,
                        arg,
                    }
                };
                Ok((!container(major)).then_some(byte))
            }
            Head::Initial => {
                let (major, info) = (byte >> 5, byte & 0x1f);
                match info {
                    0..24 => self.headed(major, u64::from(info), open)?,
                    24..28 => {
                        self.head = Head::Argument {
                            major,
                            left: 1 << (info - 24),
                            arg: 0,
                        };
                    }
                    INDEFINITE if major == SIMPLE => {
                        self.depth = self.depth.saturating_sub(1);
                        self.ended_item(open);
                    }
                    INDEFINITE => self.push(UNCOUNTED, open)?,
                    _ => return Err(ErrorKind::NotWellFormed),
                }
                Ok(Some(if container(major) {
                    byte | INDEFINITE
                } else {
                    byte
                }))
            }
        }
    }

    /// A complete head of `major` whose argument is `arg`.
    fn headed(
        &mut self,
        major: u8,
        arg: u64,
        open: &mut [MaybeUninit<u64>],
    ) -> Result<(), ErrorKind> {
        match major {
            ARRAY => self.container(arg, open),
            MAP => self.container(arg.checked_mul(2).ok_or(ErrorKind::LimitExceeded)?, open),
            BYTES | TEXT if arg > 0 => {
                self.string = arg;
                Ok(())
            }
            TAG => Ok(()),
            _ => {
                self.ended_item(open);
                Ok(())
            }
        }
    }

    /// A definite container of `items` items, which an empty one ends at once.
    fn container(&mut self, items: u64, open: &mut [MaybeUninit<u64>]) -> Result<(), ErrorKind> {
        if items == 0 {
            self.breaks += 1;
            self.ended_item(open);
            Ok(())
        } else {
            self.push(items, open)
        }
    }

    fn push(&mut self, items: u64, open: &mut [MaybeUninit<u64>]) -> Result<(), ErrorKind> {
        open.get_mut(self.depth)
            .ok_or(ErrorKind::LimitExceeded)?
            .write(items);
        self.depth += 1;
        Ok(())
    }

    /// One item ended: so does each definite container it was the last item of, with a break.
    fn ended_item(&mut self, open: &mut [MaybeUninit<u64>]) {
        while let Some(top) = self.depth.checked_sub(1) {
            let Some(left) = open
                .get_mut(top)
                .map(|counter| unsafe { counter.assume_init_mut() })
            else {
                return;
            };
            match *left {
                UNCOUNTED => return,
                1 => {
                    self.depth = top;
                    self.breaks += 1;
                }
                _ => {
                    *left -= 1;
                    return;
                }
            }
        }
    }
}

const fn container(major: u8) -> bool {
    matches!(major, ARRAY | MAP)
}

#[cfg(test)]
mod tests {
    use super::RAW_NESTING;
    use crate::error::ErrorKind;
    use crate::{RawCbor, to_slice_indefinite};

    /// `depth` arrays, one inside the other, around a 0.
    fn nested(depth: usize) -> std::vec::Vec<u8> {
        core::iter::repeat_n(0x81, depth).chain([0]).collect()
    }

    #[test]
    fn raw_contents_nest_as_deep_as_their_room() {
        let input = nested(RAW_NESTING);
        let raw: RawCbor = crate::from_slice(&input).unwrap();
        let mut out = [0u8; 32];
        assert_eq!(
            to_slice_indefinite(&raw, &mut out).map(|len| out[..len].to_vec()),
            Ok(core::iter::repeat_n(0x9f, RAW_NESTING)
                .chain([0])
                .chain(core::iter::repeat_n(0xff, RAW_NESTING))
                .collect())
        );
    }

    #[test]
    fn raw_contents_deeper_than_their_room_exceed_the_limit() {
        let input = nested(RAW_NESTING + 1);
        let raw: RawCbor = crate::from_slice(&input).unwrap();
        assert_eq!(
            to_slice_indefinite(&raw, &mut [0u8; 32]).map_err(|e| (e.kind, e.offset)),
            Err((
                ErrorKind::LimitExceeded,
                u32::try_from(RAW_NESTING).unwrap()
            ))
        );
    }

    #[test]
    fn a_type_holds_its_own_containers_beside_the_room_for_raw_contents() {
        let input = nested(RAW_NESTING);
        let raw: RawCbor = crate::from_slice(&input).unwrap();
        assert!(to_slice_indefinite(&[[raw]], &mut [0u8; 32]).is_ok());
    }

    #[test]
    fn an_out_of_room_offset_counts_the_bytes_written_before() {
        assert_eq!(
            to_slice_indefinite(&[1u8, 2, 3], &mut [0u8; 4]).map_err(|e| (e.kind, e.offset)),
            Err((ErrorKind::BufferTooSmall, 4))
        );
    }

    /// An array of `COUNT` zeros, re-formed: its head, `head` bytes wide, becomes one byte.
    fn an_array_head_of_width<const COUNT: usize>(head: usize) {
        let zeros = std::boxed::Box::new([0u8; COUNT]);
        let mut definite = std::vec![0u8; COUNT + 9];
        let mut out = std::vec![0u8; COUNT + 2];
        assert_eq!(crate::to_slice(&*zeros, &mut definite), Ok(head + COUNT));
        assert_eq!(
            to_slice_indefinite(&*zeros, &mut out).map(|len| out[..len].to_vec()),
            Ok([&[0x9f][..], &zeros[..], &[0xff]].concat())
        );
    }

    #[test]
    fn a_one_byte_head_becomes_one_byte() {
        an_array_head_of_width::<23>(1);
    }

    #[test]
    fn a_two_byte_head_becomes_one_byte() {
        an_array_head_of_width::<24>(2);
    }

    #[test]
    fn a_three_byte_head_becomes_one_byte() {
        an_array_head_of_width::<256>(3);
    }

    #[test]
    #[cfg_attr(miri, ignore = "re-forms 65,536 elements")]
    fn a_five_byte_head_becomes_one_byte() {
        an_array_head_of_width::<65_536>(5);
    }

    /// A string's head, however wide, stays as it is, and its contents with it.
    #[test]
    fn a_strings_three_byte_head_and_contents_stay() {
        let text = "a".repeat(300);
        let mut out = std::vec![0u8; 400];
        assert_eq!(
            to_slice_indefinite(&[text.as_str()], &mut out).map(|len| out[..len].to_vec()),
            Ok([b"\x9f\x79\x01\x2c".as_slice(), text.as_bytes(), b"\xff"].concat())
        );
    }
}
