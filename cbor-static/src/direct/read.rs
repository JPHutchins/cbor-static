//! Reading one item at a time from the whole input, as the engine reads it from one chunk: the
//! input ending is [`ErrorKind::UnexpectedEnd`], and an item cut short where the engine would
//! have needed it contiguous is [`ErrorKind::NeedContiguous`].

use crate::engine::{Input, Item, Skip, bit, entries, item_index, utf8};
use crate::error::ErrorKind;
use crate::scalar::Scalar;
use crate::schema::{DecKind, Decode, Layout};
use crate::stack::INDEFINITE;
use crate::wire::{Header, INDEFINITE as INDEFINITE_INFO, Major, NULL, length};

const BREAK: u8 = (Major::Simple as u8) << 5 | INDEFINITE_INFO;
const NULL_INITIAL: u8 = (Major::Simple as u8) << 5 | NULL;

/// The input left, and the field the engine's top frame would name.
pub struct Reader<'de> {
    input: Input<'de>,
    field: u8,
}

/// An index enum's variant, by its position: a unit variant is its discriminant alone; any other
/// the rest of an array whose first element is its discriminant.
pub enum Variant {
    Unit(u8),
    Payload(u8, Items),
}

/// A map's entries left, or [`INDEFINITE`] until its break, the fields it has named, and the
/// field of the container around it.
pub struct Entries {
    remaining: u64,
    seen: u64,
    outer: u8,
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
                let mut items = Items {
                    remaining: entries(header)?,
                    outer: core::mem::replace(&mut self.field, 0),
                };
                match variant(layout, payloads, items.discriminant(self)?)? {
                    (_, false) => Err(ErrorKind::TypeMismatch),
                    (index, true) => {
                        self.field = index;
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

    /// An index enum's discriminant, the first element, read as the engine reads an entry: its
    /// head, a break included.
    fn discriminant(&mut self, reader: &mut Reader) -> Result<Header, ErrorKind> {
        if self.remaining == 0 {
            return Err(ErrorKind::TypeMismatch);
        }
        let header = reader.header()?;
        match (self.remaining, header.is_break()) {
            (INDEFINITE, true) => return Err(ErrorKind::TypeMismatch),
            (_, true) => return Err(ErrorKind::NotWellFormed),
            (INDEFINITE, false) => {}
            (_, false) => self.remaining -= 1,
        }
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
            outer: core::mem::replace(&mut reader.field, 0),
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

impl Reader<'_> {
    /// The entries of a map whose fields the caller reads by key.
    ///
    /// # Errors
    /// As the engine's map struct.
    pub fn map(&mut self) -> Result<Entries, ErrorKind> {
        let header = self.item()?;
        match header.major {
            Major::Map => Ok(Entries {
                remaining: entries(header)?,
                seen: 0,
                outer: core::mem::replace(&mut self.field, 0),
            }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// Skips `items` whole items, the first of which `header` may have begun, as the engine's skip
    /// takes them from one chunk.
    fn skip(&mut self, items: u64, header: Option<Header>) -> Result<(), ErrorKind> {
        let mut skip = Skip::started(items);
        if let Some(header) = header {
            skip.on_header(header)?;
        }
        loop {
            let wanted = skip.payload_left();
            let segment = self.input.take(wanted);
            if cfg!(cbor_static_oneshot) && u64::try_from(segment.len()).unwrap_or(u64::MAX) < wanted {
                return Err(ErrorKind::NeedContiguous);
            }
            skip.payload(segment)?;
            if skip.payload_left() > 0 {
                return Err(ErrorKind::UnexpectedEnd);
            }
            if skip.done() {
                return Ok(());
            }
            skip.on_header(self.header()?)?;
        }
    }
}

impl Entries {
    /// The field whose key the next entry has, as `layout` holds the keys pre-encoded, or `None`
    /// past the last entry. An entry no key names is skipped, or under `DENY` refused once its key's
    /// head is read.
    ///
    /// # Errors
    /// [`ErrorKind::DuplicateKey`] for a field named twice, [`ErrorKind::UnknownField`] under
    /// `DENY`, or as the engine's map struct.
    pub fn field<const DENY: bool>(
        &mut self,
        reader: &mut Reader,
        layout: Option<&Layout>,
    ) -> Result<Option<u8>, ErrorKind> {
        let layout = layout.ok_or(ErrorKind::Unsupported)?;
        while self.next(reader)? {
            let key = reader.item()?;
            let (items, started) = match key.major {
                Major::Uint | Major::Nint => match item_index(layout, key) {
                    Some(field) if self.seen & bit(field) != 0 => {
                        return Err(ErrorKind::DuplicateKey);
                    }
                    Some(field) => {
                        self.seen |= bit(field);
                        reader.field = field;
                        return Ok(Some(field));
                    }
                    None => (1, None),
                },
                _ => (2, Some(key)),
            };
            if DENY {
                return Err(ErrorKind::UnknownField);
            }
            reader.skip(items, started)?;
        }
        Ok(None)
    }

    /// Whether another entry follows, taking the break that ends an indefinite map.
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

    /// The value read for `field`, or past the map's end, `absent`: a field missing there is
    /// reported at its own index, as the engine's struct close does.
    ///
    /// # Errors
    /// As `absent`.
    pub fn take<T>(
        &self,
        reader: &mut Reader,
        field: u8,
        value: Option<T>,
        absent: fn() -> Result<T, ErrorKind>,
    ) -> Result<T, ErrorKind> {
        match value {
            Some(value) => Ok(value),
            None => {
                reader.field = field;
                absent()
            }
        }
    }

    /// Ends the map.
    pub fn finish(self, reader: &mut Reader) {
        reader.field = self.outer;
    }
}

/// A map key as a straight-line struct matches it: an integer, or any other item's head.
pub enum Key {
    Uint(u64),
    Nint(u64),
    Other(Header),
}

impl Entries {
    /// The next entry's key, or `None` past the last.
    ///
    /// # Errors
    /// As the engine's map struct.
    pub fn key(&mut self, reader: &mut Reader) -> Result<Option<Key>, ErrorKind> {
        if !self.next(reader)? {
            return Ok(None);
        }
        let key = reader.item()?;
        Ok(Some(match key.major {
            Major::Uint => Key::Uint(key.arg),
            Major::Nint => Key::Nint(key.arg),
            _ => Key::Other(key),
        }))
    }

    /// Reads field `field` into `slot`, the first time its key comes.
    ///
    /// # Errors
    /// [`ErrorKind::DuplicateKey`], or as `read`.
    pub fn once<'de, T>(
        &self,
        reader: &mut Reader<'de>,
        field: u8,
        slot: &mut Option<T>,
        read: fn(&mut Reader<'de>) -> Result<T, ErrorKind>,
    ) -> Result<(), ErrorKind> {
        if slot.is_some() {
            return Err(ErrorKind::DuplicateKey);
        }
        reader.field = field;
        *slot = Some(read(reader)?);
        Ok(())
    }

    /// An entry under `key`, which no field names: skipped, or under `DENY` refused.
    ///
    /// # Errors
    /// [`ErrorKind::UnknownField`] under `DENY`, or as the engine's skip.
    pub fn unknown<const DENY: bool>(&self, reader: &mut Reader, key: Key) -> Result<(), ErrorKind> {
        if DENY {
            return Err(ErrorKind::UnknownField);
        }
        match key {
            Key::Uint(_) | Key::Nint(_) => reader.skip(1, None),
            Key::Other(header) => reader.skip(2, Some(header)),
        }
    }
}
