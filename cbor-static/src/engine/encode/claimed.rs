//! Untagged enums and head-decided sequences that hold an [`crate::AnyTag`]: its tag number is
//! known only when it is written, and a decoder gives the item to the first entry it reaches whose
//! lead starts with it. So each entry is written first, and refused when the tag number it starts
//! with is one an entry the decoder reaches before it claims. The kind's layout is its decoder's,
//! whose names hold those leads.

use core::mem::MaybeUninit;

use super::option::frameless;
use super::stopped::stop;
use super::{Child, EncOps, Part, State, field_addr, present, write};
use crate::engine::decode::{starts_narrow, starts_wide};
use crate::engine::frame_mut;
use crate::engine::pending::Pending;
use crate::error::ErrorKind;
use crate::schema::{EncKind, Layout};
use crate::stack::Frame;
use crate::wire::{Header, Major, header_len, parse};

pub static UNTAGGED_CLAIMED: EncOps = EncOps {
    open: untagged::<false>,
    next: frameless,
};

pub static UNTAGGED_CLAIMED_NARROW: EncOps = EncOps {
    open: untagged::<true>,
    next: frameless,
};

pub static SEQUENCE_HEADED_CLAIMED: EncOps = EncOps {
    open: super::sequence::headed,
    next: field::<false>,
};

pub static SEQUENCE_HEADED_CLAIMED_NARROW: EncOps = EncOps {
    open: super::sequence::headed,
    next: field::<true>,
};

/// What a sequence's frame hands back in place of its next field, so that the field is written
/// where the encoder's state is at hand.
static UNCLAIMED_FIELD: EncKind = EncKind::Select {
    ops: &EncOps {
        open: unclaimed_field::<false>,
        next: frameless,
    },
};

static UNCLAIMED_FIELD_NARROW: EncKind = EncKind::Select {
    ops: &EncOps {
        open: unclaimed_field::<true>,
        next: frameless,
    },
};

fn starts<const NARROW: bool>(layout: &Layout, index: u8, header: Header) -> bool {
    if NARROW {
        starts_narrow(layout, index, header)
    } else {
        starts_wide(layout, index, header)
    }
}

/// Opens the variant's payload as an untagged enum does, claimed by every variant before it.
fn untagged<const NARROW: bool>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let EncKind::Enum { layout, index, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    super::untagged::open(state, frames, kind, at)?.map_or(Ok(None), |payload| {
        unclaimed(state, frames, payload, |header| {
            (0..unsafe { index(at) }).any(|earlier| starts::<NARROW>(layout, earlier, header))
        })
    })
}

/// The next field as a head-decided sequence finds it, handed back as [`UNCLAIMED_FIELD`].
fn field<const NARROW: bool>(pending: &mut Pending, frame: &mut Frame) -> Result<Part, ErrorKind> {
    super::counted::next(pending, frame).map(|part| match part {
        Part::Child(_) => Part::Child(Child {
            kind: if NARROW {
                &UNCLAIMED_FIELD_NARROW
            } else {
                &UNCLAIMED_FIELD
            },
            at: core::ptr::null(),
        }),
        Part::Wrote | Part::Finished => part,
    })
}

/// Opens the field the sequence's frame, on top, stands at: claimed by the absent omissible fields
/// right before it, which a decoder reaches first.
fn unclaimed_field<const NARROW: bool>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    _: &'static EncKind,
    _: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let sequence = *frame_mut(frames, state.depth.wrapping_sub(1))?;
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = super::desc(&sequence)
    else {
        return Err(ErrorKind::Unsupported);
    };
    let base = sequence.base.cast_const();
    unclaimed(
        state,
        frames,
        Child {
            kind: kinds
                .get(usize::from(sequence.field))
                .ok_or(ErrorKind::Unsupported)?,
            at: field_addr(layout, *field_ptr, base, sequence.field),
        },
        |header| {
            (0..sequence.field)
                .rev()
                .take_while(|&earlier| {
                    layout.omissible(earlier) && !present(layout, kinds, *field_ptr, base, earlier)
                })
                .any(|earlier| starts::<NARROW>(layout, earlier, header))
        },
    )
}

/// Writes `child`, then refuses it when the head it starts with is a tag number `claimed` holds,
/// stopping the encoding before that head is drained, at the frame that was writing it.
fn unclaimed(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    child: Child,
    claimed: impl Fn(Header) -> bool,
) -> Result<Option<Child>, ErrorKind> {
    let (mark, depth) = (state.pending.written(), state.depth);
    write(state, frames, child)?;
    match Some(state.pending.since(mark))
        .and_then(|written| written.get(..header_len(*written.first()?).ok()?))
        .and_then(|head| parse(head).ok())
    {
        Some(header) if matches!(header.major, Major::Tag) && claimed(header) => {
            state.depth = depth;
            Err(stop(state, &ErrorKind::OutOfRange))
        }
        Some(_) | None => Ok(None),
    }
}
