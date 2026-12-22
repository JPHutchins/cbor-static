//! Structs as positional arrays (`#[cbor(array)]`) and tuples: every field up to the last
//! present one, so trailing absent `Option`s are truncated and earlier ones are null.

use super::{Child, EncOps, Opened, Part, State, counted};
use crate::engine::FieldPtrFn;
use crate::engine::pending::Pending;
use crate::error::ErrorKind;
use crate::schema::{EncKind, Layout};
use crate::stack::{Frame, Frames};

pub static ARRAY: EncOps = ops::<ArrayHead, false>();

/// What precedes a struct's fields.
pub(super) trait Head {
    /// Whether it says how many elements follow.
    const COUNTS: bool;

    fn write(state: &mut State, frames: &mut Frames, len: u64) -> Result<(), ErrorKind>;
}

pub(super) struct ArrayHead;

impl Head for ArrayHead {
    const COUNTS: bool = true;

    fn write(state: &mut State, _: &mut Frames, len: u64) -> Result<(), ErrorKind> {
        use crate::wire::Major;

        state.pending.head(Major::Array, len);
        Ok(())
    }
}

/// A struct's fields by position after `H`: when `OMITS`, all but its absent omissible ones, else
/// every one up to the last present.
pub(super) const fn ops<H: Head, const OMITS: bool>() -> EncOps {
    EncOps {
        open: open::<H, OMITS>,
        next: if OMITS { counted::next } else { next },
    }
}

fn open<H: Head, const OMITS: bool>(
    state: &mut State,
    frames: &mut Frames,
    Child { kind, at }: Child,
) -> Opened {
    use super::stopped::refuse_at;
    use super::{BEFORE_FIRST, opened};
    use crate::engine::push;
    use crate::stack::Phase;

    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let len = match (OMITS, H::COUNTS) {
        (true, false) => 0,
        (true, true) => counted::written(layout, kinds, *field_ptr, at)
            .ok_or_else(|| refuse_at(state, Child { kind, at }, ErrorKind::OutOfRange))?,
        (false, _) => written(layout, kinds, *field_ptr, at),
    };
    H::write(state, frames, len)?;
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: len,
            ..opened(kind, at, BEFORE_FIRST, Phase::Value)
        },
    )
    .map(|()| None)
}

/// How many elements the struct at `at` writes: every field up to the last present one.
#[expect(
    clippy::inline_always,
    reason = "each open counts its own fields without a call"
)]
#[inline(always)]
fn written(
    layout: &Layout,
    kinds: &[&EncKind],
    field_ptr: Option<FieldPtrFn>,
    at: *const u8,
) -> u64 {
    (0..kinds.len())
        .filter_map(|f| u8::try_from(f).ok())
        .rev()
        .find(|&f| super::present(layout, kinds, field_ptr, at, f))
        .map_or(0, |last| u64::from(last) + 1)
}

fn next(_: &mut Pending, frame: &mut Frame) -> Result<Part, ErrorKind> {
    use super::{desc, field_addr};

    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = desc(frame)
    else {
        return Err(ErrorKind::Unsupported);
    };
    let field = frame.field.wrapping_add(1);
    if u64::from(field) >= frame.remaining {
        return Ok(Part::Finished);
    }
    frame.field = field;
    Ok(Part::Child(Child {
        kind: kinds
            .get(usize::from(field))
            .ok_or(ErrorKind::Unsupported)?,
        at: field_addr(layout, *field_ptr, frame.base.cast_const(), field),
    }))
}
