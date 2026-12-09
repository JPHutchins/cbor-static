#![forbid(unsafe_code)]
//! Probe for 4.4c (#99), never merged: the direct path behind `from_slice`/`to_slice`, with the
//! engine's full `Error`.

use crate::engine::{Input, Item, Pending, entries, utf8};
use crate::error::{Error, ErrorKind};
use crate::scalar::Scalar;
use crate::schema::{DecKind, Decode, Encode};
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
        Ok(_) if !reader.input.rest().is_empty() => Err(failed(
            ErrorKind::TrailingInput,
            0,
            reader.input.at,
        )),
        Ok(value) => Ok(value),
        Err(ErrorKind::UnexpectedEnd) => Err(failed(ErrorKind::UnexpectedEnd, 0, bytes.len())),
        Err(ErrorKind::NeedContiguous) => Err(failed(
            ErrorKind::UnexpectedEnd,
            reader.field,
            reader.input.at,
        )),
        Err(kind) => Err(failed(kind, reader.field, reader.input.at)),
    }
}

/// Probe switches: the full `Error`, kind and offset only, or the kind alone.
fn failed(kind: ErrorKind, field: u8, offset: usize) -> Error {
    if cfg!(cbor_static_direct_kind) {
        Error::new(kind, 0, 0)
    } else if cfg!(cbor_static_direct_offset) {
        Error::new(kind, 0, offset)
    } else {
        Error::new(kind, field, offset)
    }
}

/// Whether the engine decodes an `Option` of this kind through a frame of its own, whose field is
/// 1 while a value follows.
const fn framed(kind: &DecKind) -> bool {
    matches!(kind, DecKind::Option { .. })
}

const FIELDS: bool = !cfg!(cbor_static_direct_kind) && !cfg!(cbor_static_direct_offset);

/// # Errors
/// As the engine's `to_slice`.
pub fn to_slice<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    let mut writer = Writer { out, at: 0 };
    value
        .direct_write(&mut writer)
        .map(|()| writer.at)
        .map_err(|kind| failed(kind, 0, writer.at))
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
    /// A head cut short ends the input, which the one-shot engine reports where the head starts.
    fn header(&mut self) -> Result<Header, ErrorKind> {
        match self.input.take_head()? {
            Some(header) => Ok(header),
            None if cfg!(cbor_static_oneshot) && !self.input.rest().is_empty() => {
                Err(ErrorKind::NeedContiguous)
            }
            None => Err(ErrorKind::UnexpectedEnd),
        }
    }

    fn item(&mut self) -> Result<Header, ErrorKind> {
        match self.header()? {
            header if header.is_break() => Err(ErrorKind::NotWellFormed),
            header => Ok(header),
        }
    }

    /// An item whose definite string payload, of either string major, is taken with its head.
    fn taken(&mut self, major: Major) -> Result<&'de [u8], ErrorKind> {
        let header = self.item()?;
        let payload = match (header.major, header.indefinite()) {
            (Major::Bytes | Major::Text, false) => self
                .input
                .take_exact(length(header.arg)?)
                .ok_or(ErrorKind::NeedContiguous)?,
            _ => &[],
        };
        match (header.major == major, header.indefinite()) {
            (true, false) => Ok(payload),
            (true, true) => Err(ErrorKind::IndefiniteString),
            (false, _) => Err(ErrorKind::TypeMismatch),
        }
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn scalar<T: Scalar>(&mut self) -> Result<T, ErrorKind> {
        let header = self.item()?;
        T::decode(&Item {
            header,
            payload: &[],
            strict: None,
        })
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn str(&mut self) -> Result<&'de str, ErrorKind> {
        utf8(self.taken(Major::Text)?)
    }

    /// # Errors
    /// As the engine's leaf.
    pub fn bytes(&mut self) -> Result<&'de [u8], ErrorKind> {
        self.taken(Major::Bytes)
    }

    /// # Errors
    /// As `T`'s.
    pub fn option<T: Decode<'de>>(&mut self) -> Result<Option<T>, ErrorKind> {
        if self.input.rest().first() == Some(&((Major::Simple as u8) << 5 | NULL)) {
            self.header().map(|_| None)
        } else if FIELDS && framed(T::OPTION_DECODE) {
            let outer = core::mem::replace(&mut self.field, 1);
            let value = T::direct_read(self)?;
            self.field = outer;
            Ok(Some(value))
        } else {
            T::direct_read(self).map(Some)
        }
    }

    /// # Errors
    /// A head the engine refuses for an array struct.
    pub fn array(&mut self) -> Result<Items, ErrorKind> {
        let header = self.item()?;
        match header.major {
            Major::Array => Ok(Items {
                remaining: entries(header)?,
                outer: if FIELDS { core::mem::replace(&mut self.field, 0) } else { 0 },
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
            (INDEFINITE, None) => Err(ErrorKind::UnexpectedEnd),
            (INDEFINITE, Some(_)) => Ok(true),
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
        if FIELDS {
            reader.field += 1;
        }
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
            if FIELDS {
                reader.field = self.outer;
            }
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
    /// One item's bytes: as many as fit, or under one-shot, all of them or none.
    fn item(&mut self, head: &[u8], payload: &[u8]) -> Result<(), ErrorKind> {
        if cfg!(cbor_static_oneshot) && self.out.len() - self.at < head.len() + payload.len() {
            return Err(ErrorKind::BufferTooSmall);
        }
        self.put(head)?;
        self.put(payload)
    }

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
    #[inline(never)]
    pub fn scalar<T: Scalar>(&mut self, value: T) -> Result<(), ErrorKind> {
        let mut pending = Pending::new(None);
        value.encode(&mut pending);
        self.item(pending.since(0), &[])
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
        self.item(
            Head::new(major, u64::try_from(value.len()).unwrap_or(u64::MAX)).as_bytes(),
            value,
        )
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn option<T: Encode>(&mut self, value: Option<&T>) -> Result<(), ErrorKind> {
        match value {
            Some(value) => value.direct_write(self),
            None => self.item(&[(Major::Simple as u8) << 5 | NULL], &[]),
        }
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn array(&mut self, len: usize) -> Result<(), ErrorKind> {
        self.item(
            Head::new(Major::Array, u64::try_from(len).unwrap_or(u64::MAX)).as_bytes(),
            &[],
        )
    }
}
