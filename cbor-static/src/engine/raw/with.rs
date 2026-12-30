//! A value a `#[cbor(with = module)]` field's module decodes, from tokens over exactly its
//! item, taken whole and checked as a raw item is, under the decoder's profile.

use core::marker::PhantomData;

use crate::engine::{DECODE_RAW as RAW, Item, drop_fn};
use crate::error::{Error, ErrorKind};
use crate::schema::DecKind;
use crate::token::Tokens;

/// A field's module, which reads its value from the tokens of exactly one item. The derive
/// implements it on the field's holder, for the field's place `AT` in it.
pub trait WithDecode<'de, T, const AT: usize> {
    /// # Errors
    /// Whatever the module's `decode` returns.
    fn __from_item(tokens: &mut Tokens<'de>) -> Result<T, Error>;
}

/// The descriptor of a value `M` decodes from input that outlives `'de`.
pub struct WithDecoding<'de, M, T, const AT: usize>(PhantomData<(&'de (), M, T)>);

impl<'de, M: WithDecode<'de, T, AT>, T, const AT: usize> WithDecoding<'de, M, T, AT> {
    pub const DECODE: &'static DecKind = &DecKind::Raw {
        ops: &RAW,
        store: store::<M, T, AT>,
        drop: drop_fn::<T>(),
    };
}

/// Writes what the module reads from the item's tokens, once it has read every one of them.
unsafe fn store<'de, M: WithDecode<'de, T, AT>, T, const AT: usize>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<(), ErrorKind> {
    use super::codec::borrowed;

    let mut tokens = Tokens::under(unsafe { borrowed(item.payload) }, item.strict);
    let value = M::__from_item(&mut tokens).map_err(|error| error.kind)?;
    if tokens.next().is_some() {
        return Err(ErrorKind::TrailingInput);
    }
    unsafe { dst.cast::<T>().write(value) };
    Ok(())
}
