//! [`crate::Wrapped`] over an `Option`: `None` is an empty byte string, and `Some` its value's
//! encoding, as a wrapped value's.

use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ptr;

use super::embedded::{counted_open, next};
use super::{Child, EncOps, State};
use crate::error::ErrorKind;
use crate::schema::{EncKind, Encode};
use crate::stack::Frame;
use crate::wire::{ENCODED_CBOR, Major};

/// The descriptor of a wrapped `Option<T>`.
pub struct WrappedOptionEncoding<T>(PhantomData<T>);

impl<T: Encode> WrappedOptionEncoding<T> {
    pub const ENCODE: &'static EncKind = &EncKind::Tagged {
        ops: &EncOps {
            open: open::<T>,
            next,
        },
        inner: T::ENCODE,
        tag: &ENCODED_CBOR,
    };
}

fn open<T: Encode>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    match unsafe { &*at.cast::<Option<T>>() } {
        None => {
            state.pending.head(Major::Bytes, 0);
            Ok(None)
        }
        Some(value) => counted_open::<T, false>(state, frames, kind, ptr::from_ref(value).cast()),
    }
}
