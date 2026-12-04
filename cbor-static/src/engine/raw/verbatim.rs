//! [`crate::Verbatim`]: the item taken whole, as a raw item is, and decoded as its type by a decoder
//! of its own, under the outer decoder's profile.

use core::marker::PhantomData;

use crate::engine::{DECODE_RAW, Item, drop_fn};
use crate::error::ErrorKind;
use crate::schema::{DecKind, Decode};
use crate::verbatim::Verbatim;

/// The descriptor of a verbatim `T`.
pub struct VerbatimDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Decode<'de>> VerbatimDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &DECODE_RAW,
        store: store::<T>,
        drop: drop_fn::<Verbatim<'de, T>>(),
    };
}

#[expect(
    clippy::cast_ptr_alignment,
    reason = "the slot is a Verbatim's, so its raw field's offset is aligned"
)]
unsafe fn store<'de, T: Decode<'de>>(dst: *mut u8, item: &Item<'_>) -> Result<(), ErrorKind> {
    use core::mem::offset_of;

    use super::RawCbor;
    use super::codec::borrowed;
    use super::embedded::decoded;

    unsafe {
        decoded::<T>(
            dst.add(offset_of!(Verbatim<'de, T>, value)),
            item.payload,
            item,
        )?;
        dst.add(offset_of!(Verbatim<'de, T>, raw))
            .cast::<RawCbor>()
            .write(RawCbor::new(borrowed(item.payload)));
    }
    Ok(())
}
