//! `#[cbor(sequence)]` structs: the array form without its head. The first item's head is given
//! back, and the element count is the number of items from there to the input's end, at most one
//! per field, so the items after the last field are left to the caller. An item that does not
//! end within the input counts as the last, so that decoding it reports where it fails. A struct
//! with an `Option` it omits when absent is headed instead: that field is present iff the next
//! item's head starts its value, so the items it reads end where its fields or the input do.

use core::mem::MaybeUninit;

use super::{Begin, DecOps, Flow, State, open, unnamed};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::Frame;
use crate::wire::Header;

pub static SEQUENCE: DecOps = DecOps {
    value: Begin::Header(value),
    entry: super::array::entry,
    named: unnamed,
    child_done: super::array::child_done,
    close: super::map::close,
    drop: super::map::drop,
};

pub static SEQUENCE_HEADED: DecOps = DecOps {
    value: Begin::Peek(headed),
    entry: by_wide_leads,
    named: unnamed,
    child_done: super::array::child_done,
    close: super::map::close,
    drop: super::map::drop,
};

/// [`SEQUENCE_HEADED`] over a layout of [`Narrow`](crate::lead::Narrow) leads.
pub static SEQUENCE_HEADED_NARROW: DecOps = DecOps {
    value: Begin::Peek(headed),
    entry: by_narrow_leads,
    named: unnamed,
    child_done: super::array::child_done,
    close: super::map::close,
    drop: super::map::drop,
};

fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    use super::described::give_back;
    use crate::stack::Phase;

    let DecKind::Struct { layout, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    give_back(state, input, header)?;
    open(
        state,
        frames,
        Phase::Value,
        items(input.rest(), layout.fields.len()),
    )
}

fn headed(state: &mut State, frames: &mut [MaybeUninit<Frame>], _: u8) -> Result<Flow, ErrorKind> {
    open(state, frames, crate::stack::Phase::Value, 0)
}

fn by_wide_leads(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    headed_entry(state, frames, input, super::untagged::starts_wide)
}

fn by_narrow_leads(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    headed_entry(state, frames, input, super::untagged::starts_narrow)
}

/// Reads the next item into the first field from the current one that is required or whose lead
/// `starts` it, the absent ones between taking their defaults; with no such field, or at the
/// input's end, the sequence ends. An item whose head does not parse goes to the next field, whose
/// decoding reports where it fails.
fn headed_entry(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    starts: fn(&crate::schema::Layout, u8, Header) -> bool,
) -> Result<Flow, ErrorKind> {
    use super::{at, desc, end, expect, top};

    let frame = top(state.depth, frames)?;
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    let head = Input::new(input.rest()).take_head().ok().flatten();
    match (usize::from(frame.field)..kinds.len())
        .filter_map(|f| u8::try_from(f).ok())
        .find(|&f| !layout.omissible(f) || head.is_none_or(|header| starts(layout, f, header)))
        .filter(|_| !input.rest().is_empty())
    {
        None => end(state, frames),
        Some(field) => {
            frame.field = field;
            Ok(expect(
                state,
                kinds
                    .get(usize::from(field))
                    .ok_or(ErrorKind::TypeMismatch)?,
                at(frame.base, layout, field),
            ))
        }
    }
}

/// Whether the item `header` heads starts a group laid out as `layout`: one of its fields through
/// its first required one starts with it.
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(super) fn starts_group(layout: &crate::schema::Layout, header: Header) -> bool {
    use super::untagged::starts_wide;

    (0..layout.fields.len())
        .filter_map(|f| u8::try_from(f).ok())
        .scan(true, |reaches, f| {
            let reached = *reaches;
            *reaches = layout.omissible(f);
            reached.then_some(f)
        })
        .any(|f| starts_wide(layout, f, header))
}

/// How many items `bytes` starts with, up to `most`, walking none past the last one counted.
fn items(bytes: &[u8], most: usize) -> u64 {
    use crate::engine::skip::item_len;

    (0..most)
        .try_fold((0, bytes), |(count, rest), _| {
            match (rest, item_len(rest)) {
                ([], _) => Err(count),
                (_, Ok(len)) => Ok((count + 1, rest.get(len..).unwrap_or_default())),
                (_, Err(_)) => Err(count + 1),
            }
        })
        .map_or_else(|count| count, |(count, _)| count)
}

#[cfg(test)]
mod tests {
    use super::items;

    #[test]
    fn every_whole_item_is_counted() {
        assert_eq!(items(b"\x01\x82\x02\x03\x61a", 8), 3);
    }

    #[test]
    fn items_past_the_most_are_not_counted() {
        assert_eq!(items(b"\x01\x02\x03", 2), 2);
    }

    #[test]
    fn no_bytes_are_no_items() {
        assert_eq!(items(b"", 2), 0);
    }

    #[test]
    fn an_item_cut_short_is_the_last_counted() {
        assert_eq!(items(b"\x01\x82\x02", 4), 2);
    }

    #[test]
    fn a_malformed_item_is_the_last_counted() {
        assert_eq!(items(b"\x01\xff\x02", 4), 2);
    }

    #[test]
    fn an_item_cut_short_past_the_most_is_not_walked() {
        assert_eq!(items(b"\x01\x82\x02", 1), 1);
    }
}
