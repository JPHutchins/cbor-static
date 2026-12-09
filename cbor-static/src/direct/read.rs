//! Reading one item at a time from the whole input, as the engine reads it from one chunk: the
//! input ending is [`ErrorKind::UnexpectedEnd`], and an item cut short where the engine would
//! have needed it contiguous is [`ErrorKind::NeedContiguous`].

use crate::engine::{Input, Item, entries, utf8};
use crate::error::ErrorKind;
use crate::scalar::Scalar;
use crate::schema::{DecKind, Decode};
use crate::stack::INDEFINITE;
use crate::wire::{Header, INDEFINITE as INDEFINITE_INFO, Major, NULL, length};

const BREAK: u8 = (Major::Simple as u8) << 5 | INDEFINITE_INFO;
const NULL_INITIAL: u8 = (Major::Simple as u8) << 5 | NULL;

/// The input left, and the field the engine's top frame would name.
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
    pub(super) const fn new(input: Input<'de>) -> Self {
        Self { input, field: 0 }
    }

    pub(super) fn rest(&self) -> &'de [u8] {
        self.input.rest()
    }

    pub(super) const fn offset(&self) -> usize {
        self.input.at
    }

    pub(super) const fn field(&self) -> u8 {
        self.field
    }

    /// The one-shot engine reports a head cut short where the head starts.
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

    /// The payload of a string of `major`, which, as the engine takes a string leaf's payload
    /// before its decoder looks at the head, is taken whichever string it is.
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
    /// As the engine's leaf decoder for `T`.
    pub fn scalar<T: Scalar>(&mut self) -> Result<T, ErrorKind> {
        let header = self.item()?;
        T::decode(&Item {
            header,
            payload: &[],
            strict: None,
        })
    }

    /// # Errors
    /// As the engine's borrowed text leaf.
    pub fn str(&mut self) -> Result<&'de str, ErrorKind> {
        utf8(self.taken(Major::Text)?)
    }

    /// # Errors
    /// As the engine's borrowed bytes leaf.
    pub fn bytes(&mut self) -> Result<&'de [u8], ErrorKind> {
        self.taken(Major::Bytes)
    }

    /// `None` for null; else `T`, under the field the engine's `Option` frame names while its
    /// value follows, when it decodes `Option<T>` through one.
    ///
    /// # Errors
    /// As `T`'s.
    pub fn option<T: Decode<'de>>(&mut self) -> Result<Option<T>, ErrorKind> {
        if self.input.rest().first() == Some(&NULL_INITIAL) {
            self.header().map(|_| None)
        } else if const { framed(T::OPTION_DECODE) } {
            let outer = core::mem::replace(&mut self.field, 1);
            let value = T::direct_read(self)?;
            self.field = outer;
            Ok(Some(value))
        } else {
            T::direct_read(self).map(Some)
        }
    }

    /// The elements of an array whose fields the caller reads in order.
    ///
    /// # Errors
    /// As the engine's array struct.
    pub fn array(&mut self) -> Result<Items, ErrorKind> {
        let header = self.item()?;
        match header.major {
            Major::Array => Ok(Items {
                remaining: entries(header)?,
                outer: core::mem::replace(&mut self.field, 0),
            }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

/// Whether the engine decodes an `Option` of this kind through a frame of its own.
const fn framed(kind: &DecKind) -> bool {
    matches!(kind, DecKind::Option { .. })
}

impl Items {
    /// Whether another element follows, taking the break that ends an indefinite array.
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

    /// The next element as the next field, or `absent` past the last element: a field missing
    /// there is reported at its own index, as the engine's struct close does.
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

    /// Ends an array whose struct skips fields after its last: the engine reads an element there
    /// as the head of a skipped field, which it refuses.
    ///
    /// # Errors
    /// [`ErrorKind::TypeMismatch`] for another element, once its head is read.
    pub fn finish_before_skipped(mut self, reader: &mut Reader) -> Result<(), ErrorKind> {
        if self.next(reader)? {
            reader.item()?;
            Err(ErrorKind::TypeMismatch)
        } else {
            reader.field = self.outer;
            Ok(())
        }
    }

    /// Ends the array, which holds no elements beyond its fields.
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
