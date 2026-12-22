//! `#[cbor(sequence)]` structs: the array form's fields, written as consecutive items with no head.
//! Trailing absent `Option`s are left out as an array's are, and so are absent omissible fields
//! wherever they are, which the next item's head tells a decoder.

use super::{BEFORE_FIRST, Child, EncOps, Opened, State, opened, present};
use crate::engine::push;
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Frame, Frames, Phase};

pub static SEQUENCE: EncOps = EncOps {
    open,
    next: super::array::next,
};

pub static SEQUENCE_HEADED: EncOps = EncOps {
    open: headed,
    next: super::counted::next,
};

/// Opens a headed struct's frame: each field is written when present, as its head says it is.
pub(super) fn headed(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    push(
        frames,
        &mut state.depth,
        opened(kind, at, BEFORE_FIRST, Phase::Value),
    )
    .map(|()| None)
}

/// Opens the struct's frame over every field up to the last one present.
fn open(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: (0..kinds.len())
                .filter_map(|f| u8::try_from(f).ok())
                .rev()
                .find(|&f| present(layout, kinds, *field_ptr, at, f))
                .map_or(0, |last| u64::from(last) + 1),
            ..opened(kind, at, BEFORE_FIRST, Phase::Value)
        },
    )
    .map(|()| None)
}
