#![forbid(unsafe_code)]
//! The direct path behind [`crate::from_slice`] and [`crate::to_slice`]: straight-line code per
//! type, which the codec traits' hooks name, over the engine's own head parser, UTF-8 check and
//! scalars. It accepts, refuses and writes exactly what the engine does, with the same [`Error`].

mod map;
mod read;
mod write;

pub use map::Slot;
pub use read::{Items, Reader, Variant};
pub use write::{Omittable, Value, Writer};

use crate::engine::Input;
use crate::error::{Error, ErrorKind};
use crate::schema::{Decode, Encode};

/// # Errors
/// As [`crate::from_slice`].
pub fn from_slice<'de, T: Decode<'de>>(input: &'de [u8]) -> Result<T, Error> {
    let mut reader = Reader::new(Input::new(input));
    match T::direct_read(&mut reader) {
        Ok(_) if !reader.rest().is_empty() => {
            Err(Error::new(ErrorKind::TrailingInput, 0, reader.offset()))
        }
        Ok(value) => Ok(value),
        Err(ErrorKind::UnexpectedEnd) => Err(Error::new(ErrorKind::UnexpectedEnd, 0, input.len())),
        Err(ErrorKind::NeedContiguous) => Err(Error::new(
            ErrorKind::UnexpectedEnd,
            reader.field(),
            reader.offset(),
        )),
        Err(kind) => Err(Error::new(kind, reader.field(), reader.offset())),
    }
}

/// # Errors
/// As [`crate::to_slice`].
pub fn to_slice<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    let mut writer = Writer::new(out);
    match value.direct_write(&mut writer) {
        Ok(()) => Ok(writer.written()),
        Err(kind) => Err(Error::new(kind, 0, writer.written())),
    }
}

#[cfg(test)]
mod tests;
