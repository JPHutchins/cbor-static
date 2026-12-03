//! A keyed enum flattened into a map: each variant's key is an entry of the map, whose kind is
//! that variant's [`CHOSEN`] kind. Its payload decodes into the enum with no frame of its own, and
//! the map's choice ops build the variant before marking the entry `seen`.
//!
//! A variant's kind is an enum kind whose layout has no names and places the variant's payload, and
//! whose one variant is that one; for an `Option` of the enum, an option kind around it.

use core::mem::MaybeUninit;

use super::enums::child_done;
use super::map::ops;
use super::option::{done, holds_nothing, payload_only};
use super::{After, Begin, DecOps, Flow, State, at, desc, expect, top, unnamed};
use crate::engine::bit;
use crate::error::ErrorKind;
use crate::schema::{DecKind, DecVariant, Layout};
use crate::stack::Frame;

pub static CHOSEN: DecOps = DecOps {
    value: Begin::Peek(chosen),
    entry: payload_only,
    named: unnamed,
    child_done,
    close: done,
    drop: holds_nothing,
};

pub static MAP_CHOICE: DecOps = choice(ops::<true, false, false, false>());
pub static MAP_INT_CHOICE: DecOps = choice(ops::<false, true, false, false>());
pub static MAP_MIXED_CHOICE: DecOps = choice(ops::<true, true, false, false>());
pub static MAP_DENY_CHOICE: DecOps = choice(ops::<true, false, true, false>());
pub static MAP_INT_DENY_CHOICE: DecOps = choice(ops::<false, true, true, false>());
pub static MAP_MIXED_DENY_CHOICE: DecOps = choice(ops::<true, true, true, false>());
pub static MAP_OTHER_CHOICE: DecOps = choice(ops::<true, false, false, true>());
pub static MAP_INT_OTHER_CHOICE: DecOps = choice(ops::<false, true, false, true>());
pub static MAP_MIXED_OTHER_CHOICE: DecOps = choice(ops::<true, true, false, true>());

/// A map's ops, completing and closing its entries as a map holding a keyed enum's variants does.
const fn choice(map: DecOps) -> DecOps {
    DecOps {
        child_done: chosen_done,
        close: chosen_close,
        ..map
    }
}

/// Whether `kinds` holds a keyed enum's variant.
#[must_use]
pub const fn holds_choice(kinds: &[&'static DecKind]) -> bool {
    let mut at = 0;
    while at < kinds.len() {
        if variant(kinds[at]).is_some() {
            return true;
        }
        at += 1;
    }
    false
}

/// The variant a [`CHOSEN`] kind decodes: where in the enum its payload goes, and its descriptor.
const fn variant(kind: &'static DecKind) -> Option<(&'static Layout, &'static DecVariant)> {
    match kind {
        DecKind::Enum {
            layout,
            variants: [variant],
            ..
        } if layout.names.is_empty() && layout.fields.len() == 1 => Some((layout, variant)),
        DecKind::Option { some, .. } => variant(some),
        _ => None,
    }
}

/// Decodes the variant the map's current entry keys, unless another of its enum's is already in:
/// the payload goes into its place in the enum, and the map builds the variant once it is whole.
fn chosen(state: &mut State, frames: &mut [MaybeUninit<Frame>], _: u8) -> Result<Flow, ErrorKind> {
    let map = top(state.depth, frames)?;
    let DecKind::Struct { layout, kinds, .. } = desc(map) else {
        return Err(ErrorKind::Unsupported);
    };
    if map.seen & siblings(layout, kinds, map.field) != 0 {
        return Err(ErrorKind::DuplicateKey);
    }
    let (place, DecVariant { payload, .. }) =
        variant(state.target.kind).ok_or(ErrorKind::Unsupported)?;
    Ok(expect(
        state,
        payload.ok_or(ErrorKind::Unsupported)?,
        at(state.target.dst, place, 0),
    ))
}

/// The entries of `layout` holding the same enum's other variants as entry `field`, if it is a
/// variant entry: the variant entries at its offset.
fn siblings(layout: &Layout, kinds: &[&'static DecKind], field: u8) -> u64 {
    let offset = layout
        .fields
        .get(usize::from(field))
        .filter(|_| {
            kinds
                .get(usize::from(field))
                .is_some_and(|kind| variant(kind).is_some())
        })
        .map(|place| place.offset);
    (0..kinds.len())
        .filter_map(|index| u8::try_from(index).ok())
        .filter(|&index| {
            index != field
                && kinds
                    .get(usize::from(index))
                    .is_some_and(|kind| variant(kind).is_some())
                && layout
                    .fields
                    .get(usize::from(index))
                    .map(|place| place.offset)
                    == offset
        })
        .fold(0, |mask, index| mask | bit(index))
}

/// Builds the variant whose payload just completed, then marks its entry `seen`, so the map drops the
/// enum only whole.
fn chosen_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    let kind = kinds
        .get(usize::from(frame.field))
        .ok_or(ErrorKind::Unsupported)?;
    if let Some((_, DecVariant { assemble, .. })) = variant(kind) {
        let slot = at(frame.base, layout, frame.field);
        unsafe { assemble(slot) };
        if let DecKind::Option { assemble, .. } = kind {
            unsafe { assemble(slot) };
        }
    }
    frame.seen |= bit(frame.field);
    Ok(After::Entry)
}

/// Writes the default of every field the map did not contain, and of every enum none of whose
/// variants it contained, once; an enum without one is missing at its first variant's entry.
fn chosen_close(frame: &mut Frame) -> Result<(), ErrorKind> {
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    (0..kinds.len())
        .filter_map(|f| u8::try_from(f).ok())
        .try_for_each(|field| {
            if frame.seen & (bit(field) | siblings(layout, kinds, field)) != 0 {
                return Ok(());
            }
            frame.field = field;
            let write = kinds
                .get(usize::from(field))
                .and_then(|kind| kind.default_fn())
                .ok_or(ErrorKind::MissingField)?;
            unsafe { write(at(frame.base, layout, field)) };
            frame.seen |= bit(field);
            Ok(())
        })
}
