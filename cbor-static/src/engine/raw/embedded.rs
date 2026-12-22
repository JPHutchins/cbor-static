//! [`crate::Embedded`]: a value decoded from tag 24's byte string by a decoder of its own, under the
//! outer decoder's profile, and [`crate::Wrapped`]: one decoded from a byte string alone.
//! The item is taken whole, as a raw item is.

use core::marker::PhantomData;

use crate::engine::{DECODE_RAW as RAW, Item, drop_fn};
use crate::error::ErrorKind;
use crate::schema::{DecKind, Decode};
use crate::wire::Major;

/// The descriptor of an embedded `T`, which `Embedded<T>` holds alone.
pub struct EmbeddedDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Decode<'de>> EmbeddedDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &RAW,
        store: store::<T>,
        drop: drop_fn::<T>(),
    };
}

/// The descriptor of a wrapped `T`, which `Wrapped<T>` holds alone.
pub struct WrappedDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Decode<'de>> WrappedDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &RAW,
        store: store_wrapped::<T>,
        drop: drop_fn::<T>(),
    };
}

unsafe fn store<'de, T: Decode<'de>>(dst: *mut u8, item: &Item<'_>) -> Result<(), ErrorKind> {
    unsafe { decoded::<T>(dst, contents(item)?, item) }
}

unsafe fn store_wrapped<'de, T: Decode<'de>>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<(), ErrorKind> {
    unsafe { decoded::<T>(dst, byte_string(item.payload)?, item) }
}

/// Decodes a byte string's contents, all of them, into the slot, under `item`'s profile.
pub(super) unsafe fn decoded<'de, T: Decode<'de>>(
    dst: *mut u8,
    contents: &[u8],
    item: &Item<'_>,
) -> Result<(), ErrorKind> {
    use super::codec::borrowed;
    use crate::engine::{Decoder, Fed};
    use core::mem::MaybeUninit;

    let contents = unsafe { borrowed(contents) };
    let mut decoder = Decoder::under(unsafe { &mut *dst.cast::<MaybeUninit<T>>() }, item.strict);
    match decoder.feed(contents).map_err(|error| error.kind)? {
        Fed::Done(used) if used == contents.len() => {
            decoder.finish().map(|_| ()).map_err(|error| error.kind)
        }
        Fed::Done(_) => Err(ErrorKind::TrailingInput),
        Fed::NeedInput => Err(ErrorKind::UnexpectedEnd),
    }
}

/// The contents of the definite byte string tag 24 wraps.
fn contents<'a>(item: &Item<'a>) -> Result<&'a [u8], ErrorKind> {
    use super::after_head;
    use crate::wire::ENCODED_CBOR;

    match (item.header.major, item.header.arg) {
        (Major::Tag, ENCODED_CBOR) => byte_string(after_head(item.payload)),
        (Major::Tag, _) => Err(ErrorKind::UnexpectedTag),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// The contents of the definite byte string `encoded` starts with.
pub(super) fn byte_string(encoded: &[u8]) -> Result<&[u8], ErrorKind> {
    use crate::engine::Input;
    use crate::wire::length;

    let mut input = Input::new(encoded);
    let header = input.take_head()?.ok_or(ErrorKind::UnexpectedEnd)?;
    match (header.major, header.indefinite()) {
        (Major::Bytes, false) => input
            .take_exact(length(header.arg)?)
            .ok_or(ErrorKind::UnexpectedEnd),
        (Major::Bytes, true) => Err(ErrorKind::IndefiniteString),
        _ => Err(ErrorKind::TypeMismatch),
    }
}
