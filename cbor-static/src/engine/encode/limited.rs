//! A value whose length `#[cbor(max_len = N)]` bounds, or that `#[cbor(range = ..)]` or
//! `#[cbor(literal = ..)]` checks: its own kind, behind one that checks it and opens no frame, so a
//! type without such fields links none of this. A refused value stops the encoding.

use super::option::frameless;
use super::stopped::stop;
use super::{Child, EncOps, Opened, State};
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::Frames;

pub static LIMITED: EncOps = EncOps {
    open,
    next: frameless,
};

pub static ADMITTED: EncOps = EncOps {
    open: open_admitted,
    next: frameless,
};

fn open(state: &mut State, _: &mut Frames, Child { kind, at }: Child) -> Opened {
    checked(state, kind, at, &ErrorKind::LimitExceeded)
}

fn open_admitted(state: &mut State, _: &mut Frames, Child { kind, at }: Child) -> Opened {
    checked(state, kind, at, &ErrorKind::OutOfRange)
}

/// The value as its own kind, or `refused` when the check finds none.
fn checked(
    state: &mut State,
    kind: &'static EncKind,
    at: *const u8,
    refused: &'static ErrorKind,
) -> Opened {
    let EncKind::Option { some, some_ptr, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    let within = unsafe { some_ptr(at) };
    if within.is_null() {
        return Err(stop(state, refused));
    }
    Ok(Some(Child {
        kind: some,
        at: within,
    }))
}
