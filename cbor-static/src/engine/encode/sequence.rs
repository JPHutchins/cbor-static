//! `#[cbor(sequence)]` structs: the array form's fields, written as consecutive items with no head.
//! Trailing absent `Option`s are left out as an array's are, and so are absent omissible fields
//! wherever they are, as the count rule's are.

use core::mem::MaybeUninit;

use super::{BEFORE_FIRST, Child, EncOps, State, opened, present};
use crate::engine::push;
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Frame, Phase};

pub static SEQUENCE: EncOps = EncOps {
    open,
    next: super::array::next,
};

pub static SEQUENCE_COUNTED: EncOps = EncOps {
    open: super::counted::open::<false>,
    next: super::counted::next,
};

/// Opens the struct's frame over every field up to the last one present.
fn open(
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
