//! Map structs keyed by integers, whose keys their layout holds pre-encoded, as the engine's map
//! struct reads and writes them: entries in any order, each field once, and an entry no key names
//! skipped by the engine's own skip, or refused under `deny_unknown_fields`.

use super::read::{Field, Items, Reader, Track};
use crate::engine::{Skip, bit, item_index};
use crate::error::ErrorKind;
use crate::schema::{Decode, Layout};
use crate::wire::{Header, Major};

/// A map's entries left, and the fields they have named.
pub struct Entries {
    items: Items,
    seen: u64,
}

impl<'de> Reader<'de> {
    /// The entries of a map whose fields the caller reads by key.
    ///
    /// # Errors
    /// As the engine's map struct.
    pub fn map(&mut self) -> Result<Entries, ErrorKind> {
        let head = self.item()?;
        let header = self.full(head);
        match header.major {
            Major::Map => Ok(Entries {
                items: Items::of(header, self)?,
                seen: 0,
            }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// The value of the field [`Entries::field`] named, out of line for each type.
    ///
    /// # Errors
    /// As `T`'s.
    #[inline(never)]
    pub fn value<T: Decode<'de>>(&mut self) -> Result<T, ErrorKind> {
        T::direct_read(self)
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
            self.field = Field::at(field);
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
                return Err(ErrorKind::UnexpectedEnd);
            }
            skip.payload(segment)?;
            if skip.payload_left() > 0 {
                return Err(self.ended());
            }
            if skip.done() {
                return Ok(());
            }
            let head = self.header()?;
            skip.on_header(self.full(head))?;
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
        while self.items.next(reader)? {
            let head = reader.item()?;
            let key = reader.full(head);
            let (items, started) = match key.major {
                Major::Uint | Major::Nint => match item_index(layout, key) {
                    Some(field) if self.seen & bit(field) != 0 => {
                        return Err(ErrorKind::DuplicateKey);
                    }
                    Some(field) => {
                        self.seen |= bit(field);
                        reader.field = Field::at(field);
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

    /// Ends the map, whose entries [`Entries::field`] has taken.
    pub fn finish(self, reader: &mut Reader) {
        self.items.end(reader);
    }
}
