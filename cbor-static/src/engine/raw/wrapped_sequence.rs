//! [`crate::Wrapped`] over a sequence whose every field may be absent: an empty byte string is the
//! sequence of no items.

use core::marker::PhantomData;

use crate::engine::{DECODE_RAW as RAW, Item, SequenceDecode, Sequenced, drop_fn};
use crate::error::ErrorKind;
use crate::schema::DecKind;

/// The descriptor of a wrapped sequence that may be empty.
pub struct WrappedSequenceDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: SequenceDecode<'de>> WrappedSequenceDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &RAW,
        store: store::<T>,
        drop: drop_fn::<Sequenced<T>>(),
    };
}

unsafe fn store<'de, T: SequenceDecode<'de>>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<(), ErrorKind> {
    use super::embedded::{byte_string, decoded};
    use crate::engine::no_items;

    match byte_string(item.payload)? {
        [] => unsafe {
            dst.cast::<T>()
                .write(no_items::<T>().ok_or(ErrorKind::UnexpectedEnd)?);
        },
        contents => unsafe { decoded::<Sequenced<T>>(dst, contents, item)? },
    }
    Ok(())
}
