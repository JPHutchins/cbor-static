//! The sequence and map forms of a value whose length `#[cbor(min_len = M)]` bounds from below:
//! each form's own, or its `max_len` form, whose entry step first refuses a container that ends
//! holding fewer than `M` elements or entries, before the form's close sees it.

use core::mem::MaybeUninit;

#[cfg(feature = "alloc")]
use super::{BTREE_MAP, HeapLimited, SEQ_HEAP};
use super::{Begin, DecOps, Flow, State, Step, desc, linear_map, seq, top};
#[cfg(feature = "heapless")]
use super::{LINEAR_MAP, Limited, SEQ};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::stack::Frame;

/// The forms, each ending only once it holds `M` elements or entries.
pub struct AtLeast<const M: usize>;

/// The `max_len = N` forms, each ending only once it holds `M` elements or entries.
pub struct Between<const M: usize, const N: usize>;

#[cfg(feature = "heapless")]
impl<const M: usize> AtLeast<M> {
    pub const SEQ: DecOps = DecOps {
        value: Begin::Header(seq::value),
        entry: |state, frames, input| short_of::<M>(state, frames, input, SEQ.entry),
        ..SEQ
    };
    pub const LINEAR_MAP: DecOps = DecOps {
        value: Begin::Header(linear_map::value),
        entry: |state, frames, input| short_of::<M>(state, frames, input, LINEAR_MAP.entry),
        ..LINEAR_MAP
    };
}

#[cfg(feature = "alloc")]
impl<const M: usize> AtLeast<M> {
    pub const SEQ_HEAP: DecOps = DecOps {
        value: Begin::Header(seq::value),
        entry: |state, frames, input| short_of::<M>(state, frames, input, SEQ_HEAP.entry),
        ..SEQ_HEAP
    };
    pub const BTREE_MAP: DecOps = DecOps {
        value: Begin::Header(linear_map::value),
        entry: |state, frames, input| short_of::<M>(state, frames, input, BTREE_MAP.entry),
        ..BTREE_MAP
    };
}

#[cfg(feature = "heapless")]
impl<const M: usize, const N: usize> Between<M, N> {
    pub const SEQ: DecOps = DecOps {
        entry: |state, frames, input| short_of::<M>(state, frames, input, Limited::<N>::SEQ.entry),
        ..Limited::<N>::SEQ
    };
    pub const LINEAR_MAP: DecOps = DecOps {
        entry: |state, frames, input| {
            short_of::<M>(state, frames, input, Limited::<N>::LINEAR_MAP.entry)
        },
        ..Limited::<N>::LINEAR_MAP
    };
}

#[cfg(feature = "alloc")]
impl<const M: usize, const N: usize> Between<M, N> {
    pub const SEQ_HEAP: DecOps = DecOps {
        entry: |state, frames, input| {
            short_of::<M>(state, frames, input, HeapLimited::<N>::SEQ.entry)
        },
        ..HeapLimited::<N>::SEQ
    };
    pub const BTREE_MAP: DecOps = DecOps {
        entry: |state, frames, input| {
            short_of::<M>(state, frames, input, HeapLimited::<N>::BTREE_MAP.entry)
        },
        ..HeapLimited::<N>::BTREE_MAP
    };
}

/// The form's own `entry` step, unless the top frame's container ends here holding fewer than `M`
/// elements or entries.
fn short_of<const M: usize>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    entry: Step,
) -> Result<Flow, ErrorKind> {
    if ends(state, frames, input)? && seq::index(top(state.depth, frames)?.seen) < M {
        Err(ErrorKind::OutOfRange)
    } else {
        entry(state, frames, input)
    }
}

/// Whether the top frame's container ends at the cursor: a definite one with nothing left, or an
/// indefinite one at its break. A map ends only where a key could begin.
fn ends(
    state: &State,
    frames: &mut [MaybeUninit<Frame>],
    input: &Input,
) -> Result<bool, ErrorKind> {
    use crate::schema::DecKind;
    use crate::stack::Phase;
    use crate::wire::{BREAK, UNTIL_BREAK};

    let frame = top(state.depth, frames)?;
    Ok(
        (!matches!(desc(frame), DecKind::Map { .. }) || frame.phase == Phase::Key)
            && match frame.remaining {
                0 => true,
                UNTIL_BREAK => state.carry.initial(input) == Some(BREAK),
                _ => false,
            },
    )
}
