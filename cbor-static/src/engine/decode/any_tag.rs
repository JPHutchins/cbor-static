//! [`crate::AnyTag`]'s decoding: the slot keeps the tag's number, after which the same slot takes
//! the value, which lies first in it.

use core::marker::PhantomData;

use super::{Item, Next};
use crate::any_tag::AnyTag;
use crate::engine::drop_fn;
use crate::error::ErrorKind;
use crate::schema::{DecKind, Decode, Payload};

/// The descriptor of an `AnyTag<T>`.
pub struct AnyTagDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Decode<'de>> AnyTagDecoding<'de, T> {
    pub const DECODE: &'static DecKind = &DecKind::Leaf {
        decode: dec_any_tag::<T>,
        default: None,
        drop: drop_fn::<AnyTag<T>>(),
        payload: Payload::Refused,
    };
}

unsafe fn dec_any_tag<'de, T: Decode<'de>>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    use crate::wire::{Header, Major};

    const { AnyTag::<T>::VALUE_FIRST };
    match item.header {
        Header {
            major: Major::Tag,
            arg,
            ..
        } => {
            unsafe { (&raw mut (*dst.cast::<AnyTag<T>>()).number).write(arg) };
            Ok(Next::Then(T::DECODE))
        }
        _ => Err(ErrorKind::TypeMismatch),
    }
}
