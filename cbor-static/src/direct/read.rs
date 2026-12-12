//! Reading one item at a time from the whole input, as the engine reads it from one chunk: an
//! error is where the reader stands, which for the input ending is its end, under no field.

use crate::engine::{Input, Item, entries, item_index, utf8};
use crate::error::ErrorKind;
use crate::scalar::Scalar;
use crate::schema::{DecKind, Decode, Layout};
use crate::stack::INDEFINITE;
use crate::wire::{Header, INDEFINITE as INDEFINITE_INFO, Major, NULL, length};

const BREAK: u8 = (Major::Simple as u8) << 5 | INDEFINITE_INFO;
const NULL_INITIAL: u8 = (Major::Simple as u8) << 5 | NULL;

/// The input left, and the field the engine's top frame would name.
pub struct Reader<'de> {
    pub(super) input: Input<'de>,
    pub(super) field: Field,
}

/// An index enum's variant, by its position: a unit variant is its discriminant alone; any other
/// the rest of an array whose first element is its discriminant.
pub enum Variant {
    Unit(u8),
    Payload(u8, Items),
}

/// An array's elements or a map's entries left, or [`INDEFINITE`] until its break, and the field
/// of the container around it.
pub struct Items {
    remaining: u64,
    outer: Field,
}

impl<'de> Reader<'de> {
    pub(super) fn new(input: Input<'de>) -> Self {
        Self {
            input,
            field: Field::at(0),
        }
    }

    pub(super) fn rest(&self) -> &'de [u8] {
        self.input.rest()
    }

    pub(super) const fn offset(&self) -> usize {
        self.input.at
    }

    pub(super) fn field(&self) -> u8 {
        self.field.index()
    }

    /// Nothing left after the item, or else [`ErrorKind::TrailingInput`] where it ended.
    pub(super) fn whole(&self) -> Result<(), ErrorKind> {
        if cfg!(ko_trail) || self.rest().is_empty() {
            Ok(())
        } else {
            Err(ErrorKind::TrailingInput)
        }
    }

    /// The input ended where the engine needed more, which it reports at the input's end, under
    /// no field.
    #[inline(never)]
    pub(super) fn ended(&mut self) -> ErrorKind {
        if !cfg!(ko_offset) {
            self.input.take_rest();
        }
        self.field = Field::at(0);
        ErrorKind::UnexpectedEnd
    }

    /// The one-shot engine reports a head cut short where the head starts.
    pub(super) fn header(&mut self) -> Result<Header, ErrorKind> {
        match self.input.take_head()? {
            Some(header) if cfg!(ko_indef) && header.indefinite() => Err(ErrorKind::NotWellFormed),
            Some(header) => Ok(header),
            None if cfg!(cbor_static_oneshot) && !self.input.rest().is_empty() => {
                Err(ErrorKind::UnexpectedEnd)
            }
            None => Err(self.ended()),
        }
    }

    #[cfg(not(any(feature = "lean-errors", ko_break)))]
    pub(super) fn item(&mut self) -> Result<Header, ErrorKind> {
        match self.header()? {
            header if !cfg!(ko_indef) && header.is_break() => Err(ErrorKind::NotWellFormed),
            header => Ok(header),
        }
    }

    #[cfg(any(feature = "lean-errors", ko_break))]
    pub(super) fn item(&mut self) -> Result<Header, ErrorKind> {
        self.header()
    }

    /// The payload of a string of `major`, which, as the engine takes a string leaf's payload
    /// before its decoder looks at the head, is taken whichever string it is.
    #[cfg(not(any(ko_indef, ko_strmajor)))]
    fn taken(&mut self, major: Major) -> Result<&'de [u8], ErrorKind> {
        let header = self.item()?;
        let payload = match (header.major, header.indefinite()) {
            (Major::Bytes | Major::Text, false) => self
                .input
                .take_exact(length(header.arg)?)
                .ok_or(ErrorKind::UnexpectedEnd)?,
            _ => &[],
        };
        match (header.major == major, header.indefinite()) {
            (true, false) => Ok(payload),
            (true, true) => Err(ErrorKind::IndefiniteString),
            (false, _) => Err(ErrorKind::TypeMismatch),
        }
    }

    /// The payload of a string of `major`, which, as the engine takes a string leaf's payload
    /// before its decoder looks at the head, is taken whichever string it is.
    #[cfg(any(ko_indef, ko_strmajor))]
    fn taken(&mut self, major: Major) -> Result<&'de [u8], ErrorKind> {
        let header = self.item()?;
        if cfg!(ko_strmajor) && header.major != major {
            return Err(ErrorKind::TypeMismatch);
        }
        let payload = match (header.major, !cfg!(ko_indef) && header.indefinite()) {
            (Major::Bytes | Major::Text, false) => self
                .input
                .take_exact(length(header.arg)?)
                .ok_or(ErrorKind::UnexpectedEnd)?,
            _ => &[],
        };
        match (
            header.major == major,
            !cfg!(ko_indef) && header.indefinite(),
        ) {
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
        if cfg!(ko_core_utf8) {
            return core::str::from_utf8(self.taken(Major::Text)?)
                .map_err(|_| ErrorKind::InvalidUtf8);
        }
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
            self.input.take_exact(1);
            Ok(None)
        } else if const { framed(T::OPTION_DECODE) } {
            let outer = core::mem::replace(&mut self.field, Field::at(1));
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
            Major::Array => Items::of(header, self),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

impl Reader<'_> {
    /// The variant of the index enum whose discriminants `layout` holds and whose variants with
    /// a payload `payloads` marks, under whose position as the field its payload is read, as the
    /// engine's enum frame names it once the variant is known.
    ///
    /// # Errors
    /// As the engine's index enum.
    pub fn variant(
        &mut self,
        layout: Option<&Layout>,
        payloads: &[bool],
    ) -> Result<Variant, ErrorKind> {
        let layout = layout.ok_or(ErrorKind::Unsupported)?;
        let header = self.item()?;
        match header.major {
            Major::Uint | Major::Nint => match variant(layout, payloads, header)? {
                (index, false) => Ok(Variant::Unit(index)),
                (_, true) => Err(ErrorKind::TypeMismatch),
            },
            Major::Array => {
                let mut items = Items::of(header, self)?;
                match variant(layout, payloads, items.discriminant(self)?)? {
                    (_, false) => Err(ErrorKind::TypeMismatch),
                    (index, true) => {
                        self.field = Field::at(index);
                        Ok(Variant::Payload(index, items))
                    }
                }
            }
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

/// The position of the variant whose discriminant `header` is, in any encoding, and whether it
/// has a payload.
fn variant(layout: &Layout, payloads: &[bool], header: Header) -> Result<(u8, bool), ErrorKind> {
    item_index(layout, header)
        .and_then(|index| Some((index, *payloads.get(usize::from(index))?)))
        .ok_or(ErrorKind::UnknownVariant)
}

/// Whether the engine decodes an `Option` of this kind through a frame of its own.
const fn framed(kind: &DecKind) -> bool {
    matches!(kind, DecKind::Option { .. })
}

impl Items {
    /// The items `header` counts, an array's elements or a map's entries, under the container's
    /// own fields from the first.
    pub(super) fn of(header: Header, reader: &mut Reader) -> Result<Self, ErrorKind> {
        Ok(Self {
            remaining: if cfg!(ko_indef) {
                header.arg
            } else {
                entries(header)?
            },
            outer: core::mem::replace(&mut reader.field, Field::at(0)),
        })
    }

    /// Whether another item follows, taking the break that ends an indefinite container.
    pub(super) fn next(&mut self, reader: &mut Reader) -> Result<bool, ErrorKind> {
        if cfg!(ko_indef) {
            return Ok(match self.remaining {
                0 => false,
                _ => {
                    self.remaining -= 1;
                    true
                }
            });
        }
        match (self.remaining, reader.input.rest().first()) {
            (0, _) => Ok(false),
            (INDEFINITE, Some(&BREAK)) => {
                reader.input.take_exact(1);
                self.remaining = 0;
                Ok(false)
            }
            (INDEFINITE, None) => Err(reader.ended()),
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
        let value = if cfg!(ko_count) || self.next(reader)? {
            read(reader)?
        } else {
            absent()?
        };
        reader.field.next();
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
            self.end(reader);
            Ok(())
        }
    }

    /// An index enum's discriminant, the first element: an array without one, an indefinite one
    /// ending at once included, is a mismatch.
    fn discriminant(&mut self, reader: &mut Reader) -> Result<Header, ErrorKind> {
        if !self.next(reader)? {
            return Err(ErrorKind::TypeMismatch);
        }
        let header = reader.item()?;
        match header.major {
            Major::Uint | Major::Nint => Ok(header),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// A newtype variant's payload, the element after its discriminant.
    ///
    /// # Errors
    /// [`ErrorKind::TypeMismatch`] when there is none, or as `read`.
    pub fn payload<'de, T>(
        &mut self,
        reader: &mut Reader<'de>,
        read: fn(&mut Reader<'de>) -> Result<T, ErrorKind>,
    ) -> Result<T, ErrorKind> {
        if self.next(reader)? {
            read(reader)
        } else {
            Err(ErrorKind::TypeMismatch)
        }
    }

    /// A positional variant's fields, the rest of the array after its discriminant, which they
    /// end.
    #[must_use]
    pub fn fields(&mut self, reader: &mut Reader) -> Self {
        Self {
            remaining: core::mem::replace(&mut self.remaining, 0),
            outer: core::mem::replace(&mut reader.field, Field::at(0)),
        }
    }

    /// Returns to the container around it, its items all taken.
    pub(super) fn end(self, reader: &mut Reader) {
        reader.field = self.outer;
    }

    /// Ends the array, which holds no elements beyond its fields.
    ///
    /// # Errors
    /// [`ErrorKind::TypeMismatch`] for another element.
    pub fn finish(mut self, reader: &mut Reader) -> Result<(), ErrorKind> {
        if !cfg!(ko_count) && self.next(reader)? {
            Err(ErrorKind::TypeMismatch)
        } else {
            self.end(reader);
            Ok(())
        }
    }
}

/// The field the engine's top frame would name, which an error reports.
#[cfg(not(any(feature = "lean-errors", ko_field)))]
pub(super) type Field = u8;

/// No field: every error reports field 0.
#[cfg(any(feature = "lean-errors", ko_field))]
pub(super) type Field = Untracked;

#[cfg(any(feature = "lean-errors", ko_field))]
#[derive(Clone, Copy)]
pub(super) struct Untracked;

pub(super) trait Track: Copy {
    fn at(index: u8) -> Self;
    fn index(self) -> u8;
    fn next(&mut self);
}

impl Track for u8 {
    fn at(index: u8) -> Self {
        index
    }

    fn index(self) -> u8 {
        self
    }

    fn next(&mut self) {
        *self += 1;
    }
}

#[cfg(any(feature = "lean-errors", ko_field))]
impl Track for Untracked {
    fn at(_: u8) -> Self {
        Self
    }

    fn index(self) -> u8 {
        0
    }

    fn next(&mut self) {}
}
