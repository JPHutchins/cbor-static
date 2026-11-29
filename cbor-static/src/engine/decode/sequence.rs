//! `#[cbor(sequence)]` structs: the array form without its head. The first item's head is given
//! back, and the element count is the number of items from there to the input's end, at most one
//! per field, so the items after the last field are left to the caller. An item that does not
//! end within the input counts as the last, so that decoding it reports where it fails.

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

pub static SEQUENCE_COUNTED: DecOps = DecOps {
    value: Begin::Header(value),
    entry: super::counted::entry,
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
