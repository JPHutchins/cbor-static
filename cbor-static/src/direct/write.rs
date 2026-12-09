//! Writing one item at a time into the whole output, as the engine drains each item into the
//! last output buffer: as many of its bytes as fit, or under one-shot, all of them or none.

use crate::error::ErrorKind;
use crate::scalar::{Heads, Scalar};
use crate::schema::{Encode, Layout};
use crate::wire::{Head, Major, NULL};

/// A map field's value, which [`Writer::entries`] writes under its key, unless omitted.
pub trait Value {
    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    fn write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind>;

    fn omitted(&self) -> bool {
        false
    }
}

impl<T: Encode> Value for T {
    fn write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        self.direct_write(writer)
    }
}

/// A `skip_serializing_if` field's value, omitted with its key when absent.
pub struct Omittable<'a, T>(pub &'a T);

impl<T: Encode> Value for Omittable<'_, T> {
    fn write(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        self.0.direct_write(writer)
    }

    fn omitted(&self) -> bool {
        self.0.direct_absent()
    }
}

pub struct Writer<'o> {
    out: &'o mut [u8],
    at: usize,
}

impl<'o> Writer<'o> {
    pub(super) const fn new(out: &'o mut [u8]) -> Self {
        Self { out, at: 0 }
    }

    pub(super) const fn written(&self) -> usize {
        self.at
    }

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

    fn string(&mut self, major: Major, payload: &[u8]) -> Result<(), ErrorKind> {
        self.item(
            Head::new(major, u64::try_from(payload.len()).unwrap_or(u64::MAX)).as_bytes(),
            payload,
        )
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    #[inline(never)]
    pub fn scalar<T: Scalar>(&mut self, value: T) -> Result<(), ErrorKind> {
        value.encode(self)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn str(&mut self, value: &str) -> Result<(), ErrorKind> {
        self.string(Major::Text, value.as_bytes())
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn bytes(&mut self, value: &[u8]) -> Result<(), ErrorKind> {
        self.string(Major::Bytes, value)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn option<T: Encode>(&mut self, value: Option<&T>) -> Result<(), ErrorKind> {
        match value {
            Some(value) => value.direct_write(self),
            None => self.item(&[(Major::Simple as u8) << 5 | NULL], &[]),
        }
    }

    /// The discriminant of the variant at `index` of an index enum, as its `layout` holds it
    /// pre-encoded.
    ///
    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn variant(&mut self, layout: Option<&Layout>, index: u8) -> Result<(), ErrorKind> {
        self.item(layout.ok_or(ErrorKind::Unsupported)?.name_item(index), &[])
    }

    /// The head of a variant's `len`-element array with its discriminant, its first element: one
    /// item, as the engine writes them.
    ///
    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn variant_array(
        &mut self,
        layout: Option<&Layout>,
        index: u8,
        len: usize,
    ) -> Result<(), ErrorKind> {
        self.item(
            Head::new(Major::Array, u64::try_from(len).unwrap_or(u64::MAX)).as_bytes(),
            layout.ok_or(ErrorKind::Unsupported)?.name_item(index),
        )
    }

    /// A map of the `entries` not omitted, each value under the key of its field's index in
    /// `layout`, which holds the keys pre-encoded.
    ///
    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn entries(
        &mut self,
        layout: Option<&Layout>,
        entries: &[(u8, &dyn Value)],
    ) -> Result<(), ErrorKind> {
        let layout = layout.ok_or(ErrorKind::Unsupported)?;
        let written = || entries.iter().filter(|(_, value)| !value.omitted());
        self.item(
            Head::new(
                Major::Map,
                u64::try_from(written().count()).unwrap_or(u64::MAX),
            )
            .as_bytes(),
            &[],
        )?;
        written().try_for_each(|&(index, value)| {
            self.item(layout.name_item(index), &[])?;
            value.write(self)
        })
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

/// A scalar's head, written as one item.
impl Heads for Writer<'_> {
    type Written = Result<(), ErrorKind>;

    fn head(&mut self, major: Major, arg: u64) -> Self::Written {
        self.item(Head::new(major, arg).as_bytes(), &[])
    }

    fn float(&mut self, shortest: (u8, u64)) -> Self::Written {
        self.item(Head::float(shortest).as_bytes(), &[])
    }
}
