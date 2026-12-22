//! [`crate::Wrapped`] over an `Option`: `None` is an empty byte string, and `Some` its value's
//! encoding, as a wrapped value's.

use core::marker::PhantomData;

use super::embedded::next;
use super::{Child, EncOps, Opened, State};
use crate::schema::{EncKind, Encode};
use crate::stack::Frames;
use crate::wire::ENCODED_CBOR;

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

fn open<T: Encode>(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    use super::embedded::counted_open;
    use crate::wire::Major;
    use core::ptr;

    match unsafe { &*at.cast::<Option<T>>() } {
        None => {
            state.pending.head(Major::Bytes, 0);
            Ok(None)
        }
        Some(value) => counted_open::<T, false>(
            state,
            frames,
            Child {
                kind,
                at: ptr::from_ref(value).cast(),
            },
        ),
    }
}
