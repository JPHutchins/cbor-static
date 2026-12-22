//! [`crate::Wrapped`] over an `Option`: an empty byte string is `None`; any contents are the value,
//! decoded in the slot and moved into `Some`.

use core::marker::PhantomData;

use crate::engine::{DECODE_RAW as RAW, Item, drop_fn};
use crate::error::ErrorKind;
use crate::schema::{DecKind, Decode};

/// The descriptor of a wrapped `Option<T>`.
pub struct WrappedOptionDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Decode<'de>> WrappedOptionDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &RAW,
        store: store::<T>,
        drop: drop_fn::<Option<T>>(),
    };
}

unsafe fn store<'de, T: Decode<'de>>(dst: *mut u8, item: &Item<'_>) -> Result<(), ErrorKind> {
    use super::embedded::{byte_string, decoded};
    use crate::engine::some;

    match byte_string(item.payload)? {
        [] => unsafe { dst.cast::<Option<T>>().write(None) },
        contents => unsafe {
            decoded::<T>(dst, contents, item)?;
            some::<T>(dst);
        },
    }
    Ok(())
}
