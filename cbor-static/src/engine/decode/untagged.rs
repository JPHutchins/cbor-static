//! Restricted untagged enums (D-10): the item's head picks the one variant whose payload can start
//! with it, by its initial byte's class and, for a tag, by its tag number (#13 Q9); a unit variant
//! is null. The layout stores each variant's [`Narrow`] lead, or its whole [`Lead`] when a set of
//! tag numbers must tell variants apart. The head is given back, so the payload reads it again as
//! its own; the payload decodes into the slot, then `assemble` builds the variant.

use core::mem::MaybeUninit;

use super::enums::assembled;
use super::option::{done, holds_nothing, payload_only};
use super::{Begin, DecOps, Flow, State, at, expect, open, top, unnamed};
use crate::engine::NULL_ITEM;
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::lead::{Lead, Narrow};
use crate::schema::{DecKind, DecVariant, Layout};
use crate::stack::{Frame, Phase};
use crate::wire::Header;

pub static UNTAGGED: DecOps = DecOps {
    value: Begin::Header(value),
    entry: payload_only,
    named: unnamed,
    child_done: assembled,
    close: done,
    drop: holds_nothing,
};

pub static UNTAGGED_TAGS: DecOps = DecOps {
    value: Begin::Header(by_tags),
    ..UNTAGGED
};

fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    use crate::wire::Major;

    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let starts = match header.major {
        Major::Tag => Narrow::tagged(header.arg),
        _ => Narrow::of(header.initial()),
    };
    let variant = (0..variants.len())
        .filter_map(|index| u8::try_from(index).ok())
        .find(|&index| accepts(layout, index).overlaps(starts));
    dispatched(state, frames, input, header, (layout, variants, variant))
}

/// [`value`] for a layout of whole leads.
fn by_tags(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let variant = (0..variants.len())
        .filter_map(|index| u8::try_from(index).ok())
        .find(|&index| starts_wide(layout, index, header));
    dispatched(state, frames, input, header, (layout, variants, variant))
}

/// Decodes `variant`'s payload from the head given back.
fn dispatched(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
    (layout, variants, variant): (&Layout, &[DecVariant], Option<u8>),
) -> Result<Flow, ErrorKind> {
    use super::described::give_back;

    let variant = variant.ok_or(ErrorKind::TypeMismatch)?;
    give_back(state, input, header)?;
    let dst = state.target.dst;
    open(state, frames, Phase::EnumPayload, 0)?;
    top(state.depth, frames)?.field = variant;
    Ok(expect(
        state,
        variants
            .get(usize::from(variant))
            .ok_or(ErrorKind::Unsupported)?
            .payload
            .unwrap_or(&NULL_ITEM),
        at(dst, layout, variant),
    ))
}

/// The leads variant `index`'s payload can start with.
fn accepts(layout: &Layout, index: u8) -> Narrow {
    layout
        .fields
        .get(usize::from(index))
        .and_then(|place| layout.names.get(usize::from(place.name_at)..))
        .and_then(|bytes| bytes.first_chunk::<{ Narrow::ENCODED_LEN }>())
        .map_or(Narrow::NONE, |bytes| Narrow::from_le_bytes(*bytes))
}

/// Whether the item `header` heads starts entry `index`, a variant's payload or a field, by its
/// whole lead, which the layout's names hold at a fixed stride.
pub(super) fn starts_wide(layout: &Layout, index: u8, header: Header) -> bool {
    layout
        .names
        .get(usize::from(index) * Lead::WIDE_LEN..)
        .is_some_and(|entry| Lead::wide_entry_starts(entry, header.initial(), header.arg))
}
