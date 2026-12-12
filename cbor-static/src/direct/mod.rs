#![forbid(unsafe_code)]
//! The direct path behind [`crate::from_slice`] and [`crate::to_slice`]: straight-line code per
//! type, which the codec traits' hooks name, over the engine's own head parser, UTF-8 check and
//! scalars. It accepts, refuses and writes exactly what the engine does, with the same [`Error`].

mod map;
mod read;
mod write;

pub use read::{Items, Reader, Variant};
pub use write::Writer;

use crate::engine::Input;
use crate::error::Error;
use crate::schema::{Decode, Encode};

/// # Errors
/// As [`crate::from_slice`].
pub fn from_slice<'de, T: Decode<'de>>(input: &'de [u8]) -> Result<T, Error> {
    let mut reader = Reader::new(Input::new(input));
    T::direct_read(&mut reader)
        .and_then(|value| reader.whole().map(|()| value))
        .map_err(|kind| {
            Error::new(
                kind,
                reader.field(),
                if cfg!(ko_offset) { 0 } else { reader.offset() },
            )
        })
}

/// # Errors
/// As [`crate::to_slice`].
pub fn to_slice<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    let mut writer = Writer::new(out);
    match value.direct_write(&mut writer) {
        Ok(()) => Ok(writer.written()),
        Err(kind) => Err(Error::new(
            kind,
            0,
            if cfg!(ko_offset) { 0 } else { writer.written() },
        )),
    }
}

#[cfg(test)]
mod tests;
