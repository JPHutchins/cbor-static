//! Strings copied into the value as their payload arrives, so they decode chunk by chunk, from a
//! definite or an indefinite string. The form opens no frame: its progress lives in the
//! decoder's scratch, which nothing else holds while a payload is copied.

use super::option::{done, holds_nothing, payload_only};
use super::{After, Begin, DecOps, Flow, Scratch, State, Stepped, complete, unnamed};
use crate::engine::StrictOps;
use crate::engine::input::Input;
use crate::engine::limited::{Bound, Unbounded};
use crate::engine::text::Utf8;
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::{Frame, Frames};
use crate::wire::{Header, Major, length};

/// Writes the empty value into the target.
pub type BeginFn = unsafe fn(*mut u8);
/// Copies the next segment of the payload, which starts `at` bytes in; an empty segment checks
/// that the value has room for `at` bytes.
pub type AppendFn = unsafe fn(*mut u8, usize, &[u8]) -> Result<(), ErrorKind>;
/// Checks, and completes, a value of this many bytes, under the profile `Strict` names.
pub type FinishFn = unsafe fn(*mut u8, usize, Option<&'static StrictOps>) -> Result<(), ErrorKind>;

pub static TEXT: DecOps = ops::<true, Unbounded>();
pub static BYTES: DecOps = ops::<false, Unbounded>();

/// A string of at most `MAX` bytes: text when `TEXT`.
pub const fn ops<const TEXT: bool, MAX: Bound>() -> DecOps {
    DecOps {
        value: Begin::Header(value::<TEXT, MAX>),
        entry: payload_only,
        named: unnamed,
        child_done: never_a_parent,
        close: done,
        drop: holds_nothing,
    }
}

/// The string being copied: the payload the current chunk still owes, the bytes copied so far,
/// whether chunks follow until a break, and for text, the UTF-8 state across segments.
#[derive(Clone, Copy)]
pub struct Copying {
    left: u64,
    total: usize,
    chunked: bool,
    major: Major,
    utf8: Utf8,
}

pub(super) fn value<const TEXT: bool, MAX: Bound>(
    state: &mut State,
    _: &mut Frames,
    _: &mut Input,
    header: Header,
) -> Stepped {
    use crate::engine::limited::fits;

    let major = if TEXT { Major::Text } else { Major::Bytes };
    fits::<MAX>(header, major)?;
    begin(state, header, major)
}

fn begin(state: &mut State, header: Header, major: Major) -> Stepped {
    let DecKind::Owned { begin, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    if header.major != major {
        return Err(ErrorKind::TypeMismatch);
    }
    let chunked = header.indefinite();
    state.scratch.write(Scratch {
        copy: Copying {
            left: if chunked { 0 } else { chunk(header)? },
            total: 0,
            chunked,
            major,
            utf8: Utf8::new(),
        },
    });
    unsafe { begin(state.target.dst) };
    state.step = copy;
    Ok(Flow::Continue)
}

/// Copies the payload as it arrives, then each chunk of an indefinite string up to its break.
fn copy(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    let DecKind::Owned { append, finish, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    let dst = state.target.dst;
    loop {
        let copying = unsafe { &mut state.scratch.assume_init_mut().copy };
        unsafe { append(dst, declared_end(copying), &[]) }?;
        let segment = input.take_segment(copying.left)?;
        unsafe { append(dst, copying.total, segment) }?;
        if copying.major == Major::Text {
            copying.utf8.feed(segment);
        }
        copying.total += segment.len();
        copying.left -= u64::try_from(segment.len()).unwrap_or(copying.left);
        if copying.left > 0 {
            return Ok(Flow::NeedInput);
        }
        copying.utf8.finish()?;
        if copying.chunked {
            let Some(header) = state.carry.header(input, state.strict)? else {
                return Ok(Flow::NeedInput);
            };
            let copying = unsafe { &mut state.scratch.assume_init_mut().copy };
            match (header.is_break(), header.major == copying.major) {
                (false, true) => {
                    copying.left = chunk(header)?;
                    continue;
                }
                (false, false) => return Err(ErrorKind::NotWellFormed),
                (true, _) => {}
            }
        }
        let total = unsafe { state.scratch.assume_init_ref().copy.total };
        unsafe { finish(dst, total, state.strict) }?;
        return complete(state, frames).map(|()| Flow::Continue);
    }
}

/// Where the chunk being copied ends, which the value must have room for before any of the chunk
/// is copied, so that a string too long for it fails alike in every chunking.
fn declared_end(copying: &Copying) -> usize {
    copying
        .total
        .saturating_add(usize::try_from(copying.left).unwrap_or(usize::MAX))
}

/// A definite chunk's length, which must also fit `usize`.
fn chunk(header: Header) -> Result<u64, ErrorKind> {
    if header.indefinite() {
        return Err(ErrorKind::NotWellFormed);
    }
    length(header.arg).map(|_| header.arg)
}

/// The form never holds a frame, so it is never the parent of a completed entry.
pub(super) fn never_a_parent(_: &mut Frame) -> Result<After, ErrorKind> {
    Err(ErrorKind::Unsupported)
}
