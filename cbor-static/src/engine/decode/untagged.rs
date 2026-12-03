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
    dispatched(state, frames, input, header, starts_narrow)
}

/// [`value`] for a layout of whole leads.
fn by_tags(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    dispatched(state, frames, input, header, starts_wide)
}

/// Decodes from the head given back the payload of the first variant whose lead `starts` it.
pub(super) fn dispatched(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
    starts: fn(&Layout, u8, Header) -> bool,
) -> Result<Flow, ErrorKind> {
    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let variant = (0..variants.len())
        .filter_map(|index| u8::try_from(index).ok())
        .find(|&index| starts(layout, index, header))
        .ok_or(ErrorKind::TypeMismatch)?;
    decoded(state, frames, input, header, (layout, variants, variant))
}

/// Decodes from the head given back the payload of `variant`.
pub(super) fn decoded(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
    (layout, variants, variant): (&Layout, &[DecVariant], u8),
) -> Result<Flow, ErrorKind> {
    use super::described::give_back;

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

/// Whether the item `header` heads starts entry `index`, a variant's payload or a field, by its
/// [`Narrow`] lead, which the layout's names hold at a fixed stride.
pub(in crate::engine) fn starts_narrow(layout: &Layout, index: u8, header: Header) -> bool {
    use crate::wire::Major;

    layout
        .names
        .get(usize::from(index) * Narrow::ENCODED_LEN..)
        .and_then(|bytes| bytes.first_chunk::<{ Narrow::ENCODED_LEN }>())
        .is_some_and(|bytes| {
            Narrow::from_le_bytes(*bytes).overlaps(match header.major {
                Major::Tag => Narrow::tagged(header.arg),
                _ => Narrow::of(header.initial()),
            })
        })
}

/// Whether the item `header` heads starts entry `index`, a variant's payload or a field, by its
/// whole lead, which the layout's names hold at a fixed stride.
pub(in crate::engine) fn starts_wide(layout: &Layout, index: u8, header: Header) -> bool {
    layout
        .names
        .get(usize::from(index) * Lead::WIDE_LEN..)
        .is_some_and(|entry| Lead::wide_entry_starts(entry, header.initial(), header.arg))
}
