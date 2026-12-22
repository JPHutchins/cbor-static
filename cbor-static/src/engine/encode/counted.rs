//! Positional structs some of whose `Option` fields are omitted when absent: every field but the
//! absent omissible ones, counted in the array's head. The count tells a decoder only how many
//! omissible fields are present, taken as the first ones, so a value with an absent omissible
//! field before a present one is refused rather than written as another value.

use super::array::{ArrayHead, ops};
use super::{Child, EncOps, Part, desc, field_addr, present};
use crate::engine::FieldPtrFn;
use crate::engine::pending::Pending;
use crate::error::ErrorKind;
use crate::schema::{EncKind, Layout};
use crate::stack::Frame;

pub static COUNTED: EncOps = ops::<ArrayHead, true>();

/// How many elements the struct at `at` writes: every field but its absent omissible ones, which
/// must all follow its present ones.
#[expect(
    clippy::inline_always,
    reason = "each open counts its own fields without a call"
)]
#[inline(always)]
pub(super) fn written(
    layout: &Layout,
    kinds: &[&EncKind],
    field_ptr: Option<FieldPtrFn>,
    at: *const u8,
) -> Result<u64, ErrorKind> {
    let fields = (0..kinds.len()).filter_map(|f| u8::try_from(f).ok());
    fields
        .clone()
        .filter(|&f| layout.omissible(f))
        .map(|f| present(layout, kinds, field_ptr, at, f))
        .try_fold(true, |earlier_present, present| {
            if present && !earlier_present {
                Err(ErrorKind::OutOfRange)
            } else {
                Ok(present)
            }
        })?;
    Ok(fields
        .filter(|&f| present(layout, kinds, field_ptr, at, f))
        .fold(0, |len, _| len + 1))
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
