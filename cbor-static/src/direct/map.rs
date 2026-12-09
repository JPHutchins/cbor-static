//! Map structs keyed by integers, whose keys their layout holds pre-encoded, as the engine's map
//! struct reads and writes them: entries in any order, each field once, and an entry no key names
//! skipped by the engine's own skip, or refused under `deny_unknown_fields`.

use super::read::{Items, Reader};
use crate::engine::{Skip, bit, item_index};
use crate::error::ErrorKind;
use crate::schema::{Decode, Layout};
use crate::wire::{Header, Major};

/// A field's value once its entry is read, which [`Entries::read`] fills.
pub trait Slot<'de> {
    /// # Errors
    /// As the field type's.
    fn read(&mut self, reader: &mut Reader<'de>) -> Result<(), ErrorKind>;
}

impl<'de, T: Decode<'de>> Slot<'de> for Option<T> {
    fn read(&mut self, reader: &mut Reader<'de>) -> Result<(), ErrorKind> {
        *self = Some(T::direct_read(reader)?);
        Ok(())
    }
}

/// A map's entries left, and the fields they have named.
pub struct Entries {
    items: Items,
    seen: u64,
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
                items: Items::of(header, self)?,
                seen: 0,
            }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// The value read for `field`, or past the map's end, `absent`: a field missing there is
    /// reported at its own index, as the engine's struct close does.
    ///
    /// # Errors
    /// As `absent`.
    pub fn or_absent<T>(
        &mut self,
        field: u8,
        value: Option<T>,
        absent: fn() -> Result<T, ErrorKind>,
    ) -> Result<T, ErrorKind> {
        if let Some(value) = value {
            Ok(value)
        } else {
            self.field = field;
            absent()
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
            if cfg!(cbor_static_oneshot)
                && u64::try_from(segment.len()).unwrap_or(u64::MAX) < wanted
            {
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
    pub(super) fn field<const DENY: bool>(
        &mut self,
        reader: &mut Reader,
        layout: Option<&Layout>,
    ) -> Result<Option<u8>, ErrorKind> {
        let layout = layout.ok_or(ErrorKind::Unsupported)?;
        while self.items.next(reader)? {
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

    /// Ends the map, whose entries [`Entries::read`] has taken.
    pub fn finish(self, reader: &mut Reader) {
        self.items.end(reader);
    }

    /// Reads every entry into the slot of the field its key names, by its index in `layout`,
    /// which holds the keys pre-encoded.
    ///
    /// # Errors
    /// As [`Entries::field`], or as a slot's.
    pub fn read<'de, const DENY: bool>(
        &mut self,
        reader: &mut Reader<'de>,
        layout: Option<&Layout>,
        slots: &mut [(u8, &mut dyn Slot<'de>)],
    ) -> Result<(), ErrorKind> {
        while let Some(field) = self.field::<DENY>(reader, layout)? {
            if let Some((_, slot)) = slots.iter_mut().find(|(index, _)| *index == field) {
                slot.read(reader)?;
            }
        }
        Ok(())
    }
}
