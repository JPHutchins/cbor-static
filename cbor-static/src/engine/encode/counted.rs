//! Positional structs some of whose `Option` fields are omitted when absent: every field but the
//! absent omissible ones, counted in the array's head. The count tells a decoder only how many
//! omissible fields are present, taken as the first ones, so a value with an absent omissible
//! field before a present one is refused rather than written as another value.

use core::mem::MaybeUninit;

use super::{BEFORE_FIRST, Child, EncOps, Part, State, desc, field_addr, opened, present};
use crate::engine::pending::Pending;
use crate::engine::push;
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Frame, Phase};
use crate::wire::Major;

pub static COUNTED: EncOps = EncOps {
    open: open::<true>,
    next,
};

/// Opens the struct's frame, after its array head when `HEAD`.
pub(super) fn open<const HEAD: bool>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let fields = (0..kinds.len()).filter_map(|f| u8::try_from(f).ok());
    fields
        .clone()
        .filter(|&f| layout.omissible(f))
        .map(|f| present(layout, kinds, *field_ptr, at, f))
        .try_fold(true, |earlier_present, present| {
            if present && !earlier_present {
                Err(ErrorKind::OutOfRange)
            } else {
                Ok(present)
            }
        })?;
    if HEAD {
        state.pending.head(
            Major::Array,
            fields
                .filter(|&f| present(layout, kinds, *field_ptr, at, f))
                .fold(0, |len, _| len + 1),
        );
    }
    push(
        frames,
        &mut state.depth,
        opened(kind, at, BEFORE_FIRST, Phase::Value),
    )
    .map(|()| None)
}

pub(super) fn next(_: &mut Pending, frame: &mut Frame) -> Result<Part, ErrorKind> {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = desc(frame)
    else {
        return Err(ErrorKind::Unsupported);
    };
    let base = frame.base.cast_const();
    let Some(field) = (usize::from(frame.field.wrapping_add(1))..kinds.len())
        .filter_map(|f| u8::try_from(f).ok())
        .find(|&f| present(layout, kinds, *field_ptr, base, f))
    else {
        return Ok(Part::Finished);
    };
    frame.field = field;
    Ok(Part::Child(Child {
        kind: kinds
            .get(usize::from(field))
            .ok_or(ErrorKind::Unsupported)?,
        at: field_addr(layout, *field_ptr, base, field),
    }))
}
