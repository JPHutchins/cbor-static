//! An encoding stopped at an error by a form whose open can fail on the value itself: the
//! encoder restarts at a root whose open fails with that error again, so each later resume returns
//! it and writes nothing. Only such forms link this; `resume` itself is unchanged.

use super::option::frameless;
use super::{Child, EncOps, Opened, State};
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::Frames;

static STOPPED: EncOps = frameless(open);

static ROOT: EncKind = EncKind::Select { ops: &STOPPED };

/// Stops the encoding at `kind`, keeping the depth and offset its error reports.
pub(crate) fn stop(state: &mut State, kind: &'static ErrorKind) -> ErrorKind {
    use crate::engine::pending::Pending;
    use core::ptr;

    state.root = &ROOT;
    state.value = ptr::from_ref(kind).cast();
    state.started = false;
    state.pending = Pending::new(None);
    *kind
}

/// Refuses a child whose open found `refused` before it wrote or pushed anything: the encoder
/// restarts at the child, so each later resume opens and refuses it again. Its ops are linked
/// already, unlike [`stop`]'s.
pub(super) fn refuse_at(
    state: &mut State,
    Child { kind, at }: Child,
    refused: ErrorKind,
) -> ErrorKind {
    state.root = kind;
    state.value = at;
    state.started = false;
    refused
}

/// Fails with the kind the root holds, stopping again, since beginning the root marked the
/// encoding started.
fn open(state: &mut State, _: &mut Frames, Child { at, .. }: Child) -> Opened {
    Err(stop(state, unsafe { &*at.cast::<ErrorKind>() }))
}

/// `kind` where [`stop`] can keep it.
pub(crate) const fn promoted(kind: ErrorKind) -> &'static ErrorKind {
    match kind {
        ErrorKind::UnexpectedEnd => &ErrorKind::UnexpectedEnd,
        ErrorKind::NotWellFormed => &ErrorKind::NotWellFormed,
        ErrorKind::TypeMismatch => &ErrorKind::TypeMismatch,
        ErrorKind::OutOfRange => &ErrorKind::OutOfRange,
        ErrorKind::InvalidUtf8 => &ErrorKind::InvalidUtf8,
        ErrorKind::DuplicateKey => &ErrorKind::DuplicateKey,
        ErrorKind::MissingField => &ErrorKind::MissingField,
        ErrorKind::UnknownVariant => &ErrorKind::UnknownVariant,
        ErrorKind::UnexpectedTag => &ErrorKind::UnexpectedTag,
        ErrorKind::IndefiniteString => &ErrorKind::IndefiniteString,
        ErrorKind::NeedContiguous => &ErrorKind::NeedContiguous,
        ErrorKind::Unsupported => &ErrorKind::Unsupported,
        ErrorKind::LimitExceeded => &ErrorKind::LimitExceeded,
        ErrorKind::BufferTooSmall => &ErrorKind::BufferTooSmall,
        ErrorKind::TrailingInput => &ErrorKind::TrailingInput,
        ErrorKind::UnknownField => &ErrorKind::UnknownField,
        ErrorKind::NotDeterministic => &ErrorKind::NotDeterministic,
        ErrorKind::OutOfMemory => &ErrorKind::OutOfMemory,
        #[cfg(feature = "serde")]
        ErrorKind::Custom => &ErrorKind::Custom,
    }
}
