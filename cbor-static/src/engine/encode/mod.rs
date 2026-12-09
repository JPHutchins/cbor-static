//! The encode core: leaves, output chunking and the frame stack. Every structural form is reached
//! only through the [`EncOps`] in its descriptor, so a firmware links only the forms it uses (D-22).

mod any_tag;
mod array;
#[cfg(feature = "alloc")]
mod btree;
mod by_keys;
mod cbor_tag;
mod chunks;
mod claimed;
mod counted;
mod deterministic;
mod elements;
mod embedded;
#[cfg(any(feature = "heapless", feature = "alloc"))]
mod entries;
#[cfg(any(feature = "heapless", feature = "alloc"))]
mod entries_within;
mod enums;
mod index;
mod limited;
#[cfg(any(feature = "heapless", feature = "alloc"))]
mod linear_map;
mod map;
mod option;
#[cfg(any(feature = "heapless", feature = "alloc"))]
mod seq;
mod sequence;
#[cfg(any(feature = "heapless", feature = "alloc"))]
mod spliced;
mod stopped;
mod tag;
mod tagged;
mod untagged;
mod with;
mod wrapped_option;

use core::mem::MaybeUninit;
use core::ptr;

pub use any_tag::{AnyTagEncoding, holds_any_tag};
pub use array::ARRAY;
#[cfg(feature = "alloc")]
pub use btree::BTREE_MAP;
pub use by_keys::KeysEncoding;
pub use cbor_tag::CBOR_TAG;
pub use chunks::{BYTES as BYTE_CHUNKS, TEXT as TEXT_CHUNKS};
pub use claimed::{
    SEQUENCE_HEADED_CLAIMED, SEQUENCE_HEADED_CLAIMED_NARROW, UNTAGGED_CLAIMED,
    UNTAGGED_CLAIMED_NARROW,
};
pub use counted::COUNTED;
pub use deterministic::{BYTEWISE, DeterministicOps, LENGTH_FIRST};
pub use elements::ELEMENTS;
pub use embedded::{EmbeddedEncoding, WrappedEncoding};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use entries::ENTRIES;
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use entries_within::Within as EntriesWithin;
pub use enums::EXTERNAL;
pub(in crate::engine) use enums::payload_at;
pub use index::{INDEX, INDEX_POSITIONAL, INDEXED, INDEXED_COUNTED};
pub use limited::{ADMITTED, LIMITED};
#[cfg(feature = "heapless")]
pub use linear_map::LINEAR_MAP;
pub use map::{MAP, MAP_OTHER};
pub use option::OPTION;
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use seq::SEQ;
pub use sequence::{SEQUENCE, SEQUENCE_HEADED};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use spliced::SPLICED;
pub use tag::TAG;
pub use tagged::{ADJACENT, INTERNAL};
pub use untagged::UNTAGGED;
pub use with::{WithEncode, WithEncoding};
pub use wrapped_option::WrappedOptionEncoding;

use super::pending::Pending;
use super::{Progress, frame_mut, top_field};
use crate::engine::FieldPtrFn;
use crate::error::{Error, ErrorKind};
use crate::schema::{EncKind, Layout};
use crate::stack::{Depth, Frame, Phase};

type OnOpen = fn(
    &mut State,
    &mut [MaybeUninit<Frame>],
    &'static EncKind,
    *const u8,
) -> Result<Option<Child>, ErrorKind>;

/// A frame's `field` before it reaches field 0.
const BEFORE_FIRST: u8 = u8::MAX;

/// One structural form's encode handlers.
pub struct EncOps {
    /// Begins a value of this form: writes its heads, then opens a frame or names the value to
    /// encode in its place.
    open: OnOpen,
    /// Produces the next part of the top frame's value.
    next: fn(&mut Pending, &mut Frame) -> Result<Part, ErrorKind>,
}

/// A value to encode next, and where it lives.
struct Child {
    kind: &'static EncKind,
    at: *const u8,
}

enum Part {
    Wrote,
    Child(Child),
    Finished,
}

pub struct State {
    root: &'static EncKind,
    value: *const u8,
    depth: Depth,
    started: bool,
    pending: Pending,
    offset: usize,
}

impl State {
    #[inline(never)]
    pub(crate) const fn new(root: &'static EncKind, value: *const u8) -> Self {
        Self {
            root,
            value,
            depth: 0,
            started: false,
            pending: Pending::new(None),
            offset: 0,
        }
    }

    /// An encoder under the deterministic encoding `deterministic` names, if any.
    pub(crate) const fn under(
        kind: &'static EncKind,
        at: *const u8,
        deterministic: Option<&'static DeterministicOps>,
    ) -> Self {
        match deterministic {
            Some(ops) => Self::deterministic(kind, at, ops),
            None => Self::new(kind, at),
        }
    }

    /// An encoder of a root type that selects deterministic encoding (D-11b).
    #[inline(never)]
    pub(crate) const fn deterministic(
        root: &'static EncKind,
        value: *const u8,
        ops: &'static DeterministicOps,
    ) -> Self {
        Self {
            root,
            value,
            depth: 0,
            started: false,
            pending: Pending::new(Some(ops)),
            offset: 0,
        }
    }
}

#[inline(never)]
pub fn resume(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    out: &mut [u8],
) -> Result<Progress, Error> {
    let mut written = 0;
    loop {
        let drained = state
            .pending
            .drain(out.get_mut(written..).unwrap_or(&mut []));
        written += drained;
        state.offset += drained;
        if !state.pending.is_empty() {
            return Ok(Progress::NeedSpace(written));
        }
        if !advance(state, frames).map_err(|kind| {
            Error::new(
                kind,
                if cfg!(feature = "lean-errors") {
                    0
                } else {
                    top_field(frames, state.depth)
                },
                state.offset,
            )
        })? {
            return Ok(Progress::Done(written));
        }
    }
}

/// The encoding's next byte, or `None` past its end: no output buffer, so no build's drain can
/// stall it.
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) fn next_byte(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
) -> Result<Option<u8>, ErrorKind> {
    loop {
        if let Some(byte) = state.pending.pop() {
            return Ok(Some(byte));
        }
        if !advance(state, frames)? {
            return Ok(None);
        }
    }
}

/// The bytewise order of two values' encodings, each encoded a byte at a time on half of `frames`:
/// how `Strict` checks a map's keys rise (#12 Q29) and a deterministic map sorts them (Q33).
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) fn bytewise(
    kind: &'static EncKind,
    a: *const u8,
    b: *const u8,
    frames: &mut [MaybeUninit<Frame>],
    deterministic: Option<&'static DeterministicOps>,
) -> Result<core::cmp::Ordering, ErrorKind> {
    let (for_a, for_b) = frames.split_at_mut(frames.len() / 2);
    let (mut a, mut b) = (
        State::under(kind, a, deterministic),
        State::under(kind, b, deterministic),
    );
    loop {
        match (next_byte(&mut a, for_a)?, next_byte(&mut b, for_b)?) {
            (Some(x), Some(y)) if x == y => {}
            (x, y) => return Ok(x.cmp(&y)),
        }
    }
}

/// The length of a value's encoding, encoded a byte at a time on `frames`.
#[cfg(any(feature = "heapless", feature = "alloc"))]
fn encoded_len(
    kind: &'static EncKind,
    at: *const u8,
    frames: &mut [MaybeUninit<Frame>],
    deterministic: Option<&'static DeterministicOps>,
) -> Result<usize, ErrorKind> {
    let mut state = State::under(kind, at, deterministic);
    let mut len = 0;
    while next_byte(&mut state, frames)?.is_some() {
        len += 1;
    }
    Ok(len)
}

fn advance(state: &mut State, frames: &mut [MaybeUninit<Frame>]) -> Result<bool, ErrorKind> {
    if !state.started {
        state.started = true;
        return emit(state, frames, state.root, state.value).map(|()| true);
    }
    while let Some(top) = state.depth.checked_sub(1) {
        let frame = frame_mut(frames, top)?;
        match (ops(desc(frame))?.next)(&mut state.pending, frame)? {
            Part::Wrote => return Ok(true),
            Part::Child(Child { kind, at }) => return emit(state, frames, kind, at).map(|()| true),
            Part::Finished => state.depth = top,
        }
    }
    Ok(false)
}

fn emit(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<(), ErrorKind> {
    write(state, frames, Child { kind, at })
}

/// Writes `child` until it opens no further child: its leaf, or the head its ops write as they
/// push its frame.
#[expect(
    clippy::inline_always,
    reason = "a caller besides emit must not move emit in .text"
)]
#[inline(always)]
fn write(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    mut next: Child,
) -> Result<(), ErrorKind> {
    loop {
        match next.kind {
            EncKind::Leaf { encode, .. } => {
                unsafe { encode(next.at, &mut state.pending) };
                return Ok(());
            }
            EncKind::Struct { ops, .. }
            | EncKind::Enum { ops, .. }
            | EncKind::Array { ops, .. }
            | EncKind::Option { ops, .. }
            | EncKind::Chunks { ops }
            | EncKind::Seq { ops, .. }
            | EncKind::Tagged { ops, .. }
            | EncKind::Map { ops, .. }
            | EncKind::Select { ops } => match (ops.open)(state, frames, next.kind, next.at)? {
                Some(child) => next = child,
                None => return Ok(()),
            },
            #[cfg(feature = "alloc")]
            EncKind::Ordered { ops, .. } => match (ops.open)(state, frames, next.kind, next.at)? {
                Some(child) => next = child,
                None => return Ok(()),
            },
        }
    }
}

/// A frame for `kind`'s value at `at`, positioned at `field` in `phase`.
fn opened(kind: &'static EncKind, at: *const u8, field: u8, phase: Phase) -> Frame {
    Frame {
        remaining: 0,
        seen: 0,
        desc: ptr::from_ref(kind).cast(),
        base: at.cast_mut(),
        field,
        phase,
    }
}

fn present(
    layout: &Layout,
    kinds: &[&EncKind],
    field_ptr: Option<FieldPtrFn>,
    base: *const u8,
    field: u8,
) -> bool {
    match (
        layout.fields.get(usize::from(field)),
        kinds.get(usize::from(field)),
    ) {
        (
            Some(place),
            Some(
                EncKind::Leaf {
                    absent: Some(absent),
                    ..
                }
                | EncKind::Option {
                    absent: Some(absent),
                    ..
                },
            ),
        ) if place.omit_if_absent => !unsafe { absent(field_addr(layout, field_ptr, base, field)) },
        _ => true,
    }
}

fn field_addr(
    layout: &Layout,
    field_ptr: Option<FieldPtrFn>,
    base: *const u8,
    field: u8,
) -> *const u8 {
    match field_ptr {
        Some(glue) => unsafe { glue(base, field) },
        None => base.wrapping_add(
            layout
                .fields
                .get(usize::from(field))
                .map_or(0, |place| usize::try_from(place.offset).unwrap_or(0)),
        ),
    }
}

fn desc(frame: &Frame) -> &'static EncKind {
    unsafe { &*frame.desc.cast::<EncKind>() }
}

fn ops(kind: &EncKind) -> Result<&'static EncOps, ErrorKind> {
    match kind {
        EncKind::Struct { ops, .. }
        | EncKind::Enum { ops, .. }
        | EncKind::Array { ops, .. }
        | EncKind::Option { ops, .. }
        | EncKind::Chunks { ops }
        | EncKind::Seq { ops, .. }
        | EncKind::Tagged { ops, .. }
        | EncKind::Map { ops, .. }
        | EncKind::Select { ops } => Ok(ops),
        #[cfg(feature = "alloc")]
        EncKind::Ordered { ops, .. } => Ok(ops),
        EncKind::Leaf { .. } => Err(ErrorKind::Unsupported),
    }
}
