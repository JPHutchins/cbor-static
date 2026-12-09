#![forbid(unsafe_code)]
//! Probe for 4.4c (#99), never merged: the direct path behind `from_slice`/`to_slice`, with the
//! engine's full `Error`.

use crate::engine::{Input, Item, Pending, entries, utf8};
use crate::error::{Error, ErrorKind};
use crate::scalar::Scalar;
use crate::schema::{Decode, Encode};
use crate::wire::{Head, Header, Major, NULL, length};

const INDEFINITE: u64 = u64::MAX;
const BREAK: u8 = (Major::Simple as u8) << 5 | 31;

/// # Errors
/// As the engine's `from_slice`.
pub fn from_slice<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    let mut reader = Reader {
        input: Input::new(bytes),
        field: 0,
    };
    match T::direct_read(&mut reader) {
        Ok(_) if !reader.input.rest().is_empty() => Err(Error::new(
            ErrorKind::TrailingInput,
            0,
            reader.input.at,
        )),
        Ok(value) => Ok(value),
        Err(ErrorKind::UnexpectedEnd) => Err(Error::new(ErrorKind::UnexpectedEnd, 0, bytes.len())),
        Err(ErrorKind::NeedContiguous) => Err(Error::new(
            ErrorKind::UnexpectedEnd,
            reader.field,
            reader.input.at,
        )),
        Err(kind) => Err(Error::new(kind, reader.field, reader.input.at)),
    }
}

/// # Errors
/// As the engine's `to_slice`.
pub fn to_slice<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    let mut writer = Writer { out, at: 0 };
    value
        .direct_write(&mut writer)
        .map(|()| writer.at)
        .map_err(|kind| Error::new(kind, 0, writer.at))
}

pub struct Reader<'de> {
    input: Input<'de>,
    field: u8,
}

/// An array's elements left, or [`INDEFINITE`] until its break, and the field of the container
/// around it.
pub struct Items {
    remaining: u64,
    outer: u8,
}

impl<'de> Reader<'de> {
    fn header(&mut self) -> Result<Header, ErrorKind> {
        self.input.take_head()?.ok_or(ErrorKind::UnexpectedEnd)
    }

    fn payload(&mut self, header: Header, major: Major) -> Result<&'de [u8], ErrorKind> {
        match (header.major == major, header.indefinite()) {
            (true, false) => self
                .input
                .take_exact(length(header.arg)?)
                .ok_or(ErrorKind::NeedContiguous),
            (true, true) => Err(ErrorKind::IndefiniteString),
            (false, _) => Err(ErrorKind::TypeMismatch),
        }
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn scalar<T: Scalar>(&mut self) -> Result<T, ErrorKind> {
        let header = self.header()?;
        T::decode(&Item {
            header,
            payload: &[],
            strict: None,
        })
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn str(&mut self) -> Result<&'de str, ErrorKind> {
        let header = self.header()?;
        utf8(self.payload(header, Major::Text)?)
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn bytes(&mut self) -> Result<&'de [u8], ErrorKind> {
        let header = self.header()?;
        self.payload(header, Major::Bytes)
    }

    /// # Errors
    /// As `T`'s.
    pub fn option<T: Decode<'de>>(&mut self) -> Result<Option<T>, ErrorKind> {
        if self.input.rest().first() == Some(&((Major::Simple as u8) << 5 | NULL)) {
            self.header().map(|_| None)
        } else {
            T::direct_read(self).map(Some)
        }
    }

    /// # Errors
    /// A head the engine refuses for an array struct.
    pub fn array(&mut self) -> Result<Items, ErrorKind> {
        let header = self.header()?;
        match header.major {
            Major::Array => Ok(Items {
                remaining: entries(header)?,
                outer: core::mem::replace(&mut self.field, 0),
            }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

impl Items {
    fn next(&mut self, reader: &mut Reader) -> Result<bool, ErrorKind> {
        match (self.remaining, reader.input.rest().first()) {
            (0, _) => Ok(false),
            (INDEFINITE, Some(&BREAK)) => reader.header().map(|_| {
                self.remaining = 0;
                false
            }),
            (INDEFINITE, _) => Ok(true),
            (_, _) => {
                self.remaining -= 1;
                Ok(true)
            }
        }
    }

    /// The next element as a field, or `absent` past the last.
    ///
    /// # Errors
    /// As `read`, or `absent`.
    pub fn field<'de, T>(
        &mut self,
        reader: &mut Reader<'de>,
        read: fn(&mut Reader<'de>) -> Result<T, ErrorKind>,
        absent: fn() -> Result<T, ErrorKind>,
    ) -> Result<T, ErrorKind> {
        let value = if self.next(reader)? {
            read(reader)?
        } else {
            absent()?
        };
        reader.field += 1;
        Ok(value)
    }

    /// Ends an array struct, which takes no elements beyond its fields.
    ///
    /// # Errors
    /// [`ErrorKind::TypeMismatch`] for another element.
    pub fn finish(mut self, reader: &mut Reader) -> Result<(), ErrorKind> {
        if self.next(reader)? {
            Err(ErrorKind::TypeMismatch)
        } else {
            reader.field = self.outer;
            Ok(())
        }
    }
}

/// # Errors
/// [`ErrorKind::MissingField`].
pub const fn required<T>() -> Result<T, ErrorKind> {
    Err(ErrorKind::MissingField)
}

pub struct Writer<'o> {
    out: &'o mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) -> Result<(), ErrorKind> {
        let written = self
            .out
            .get_mut(self.at..)
            .unwrap_or_default()
            .iter_mut()
            .zip(bytes)
            .map(|(d, s)| *d = *s)
            .count();
        self.at += written;
        if written == bytes.len() {
            Ok(())
        } else {
            Err(ErrorKind::BufferTooSmall)
        }
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn scalar<T: Scalar>(&mut self, value: T) -> Result<(), ErrorKind> {
        let mut pending = Pending::new(None);
        value.encode(&mut pending);
        self.put(pending.since(0))
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn str(&mut self, value: &str) -> Result<(), ErrorKind> {
        self.bytes_as(Major::Text, value.as_bytes())
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn bytes(&mut self, value: &[u8]) -> Result<(), ErrorKind> {
        self.bytes_as(Major::Bytes, value)
    }

    fn bytes_as(&mut self, major: Major, value: &[u8]) -> Result<(), ErrorKind> {
        self.put(Head::new(major, u64::try_from(value.len()).unwrap_or(u64::MAX)).as_bytes())?;
        self.put(value)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn option<T: Encode>(&mut self, value: Option<&T>) -> Result<(), ErrorKind> {
        match value {
            Some(value) => value.direct_write(self),
            None => self.put(&[(Major::Simple as u8) << 5 | NULL]),
        }
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn array(&mut self, len: usize) -> Result<(), ErrorKind> {
        self.put(Head::new(Major::Array, u64::try_from(len).unwrap_or(u64::MAX)).as_bytes())
    }
}
