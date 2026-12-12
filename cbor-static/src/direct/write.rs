//! Writing one item at a time into the whole output, as the engine drains each item into the
//! last output buffer: as many of its bytes as fit, or under one-shot, all of them or none.

use crate::error::ErrorKind;
use crate::scalar::{Heads, Scalar};
use crate::schema::{Encode, Layout};
use crate::wire::{Head, Major, NULL, preferred};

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

    /// The head of `major` with argument `arg`, then `payload`: one item.
    fn head(&mut self, major: Major, arg: u64, payload: &[u8]) -> Result<(), ErrorKind> {
        match u32::try_from(arg) {
            Ok(arg) => self.narrow(major, arg, payload),
            Err(_) => self.item(Head::new(major, arg).as_bytes(), payload),
        }
    }

    /// As [`Writer::head`], for an argument of 32 bits or less.
    fn narrow(&mut self, major: Major, arg: u32, payload: &[u8]) -> Result<(), ErrorKind> {
        let (info, width) = preferred(arg);
        let be = arg.to_be_bytes();
        let argument = be.get(be.len() - width..).unwrap_or_default();
        if cfg!(cbor_static_oneshot) && self.out.len() - self.at < 1 + width + payload.len() {
            return Err(ErrorKind::BufferTooSmall);
        }
        self.byte((major as u8) << 5 | info)?;
        self.put(argument)?;
        self.put(payload)
    }

    fn byte(&mut self, byte: u8) -> Result<(), ErrorKind> {
        let slot = self.out.get_mut(self.at).ok_or(ErrorKind::BufferTooSmall)?;
        *slot = byte;
        self.at += 1;
        Ok(())
    }

    /// The head of `major` counting `len`, then `payload`: one item.
    fn counted(&mut self, major: Major, len: usize, payload: &[u8]) -> Result<(), ErrorKind> {
        match u32::try_from(len) {
            Ok(len) => self.narrow(major, len, payload),
            Err(_) => self.head(major, u64::try_from(len).unwrap_or(u64::MAX), payload),
        }
    }

    fn string(&mut self, major: Major, payload: &[u8]) -> Result<(), ErrorKind> {
        self.counted(major, payload.len(), payload)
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
        self.counted(
            Major::Array,
            len,
            layout.ok_or(ErrorKind::Unsupported)?.name_item(index),
        )
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    #[inline(never)]
    pub fn map(&mut self, len: usize) -> Result<(), ErrorKind> {
        self.counted(Major::Map, len, &[])
    }

    /// The key of field `index`, as `layout` holds it pre-encoded.
    ///
    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn key(&mut self, layout: Option<&Layout>, index: u8) -> Result<(), ErrorKind> {
        self.item(layout.ok_or(ErrorKind::Unsupported)?.name_item(index), &[])
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    #[inline(never)]
    pub fn array(&mut self, len: usize) -> Result<(), ErrorKind> {
        self.counted(Major::Array, len, &[])
    }
}

/// A scalar's head, written as one item.
impl Heads for Writer<'_> {
    type Written = Result<(), ErrorKind>;

    fn head(&mut self, major: Major, arg: u64) -> Self::Written {
        Writer::head(self, major, arg, &[])
    }

    fn narrow(&mut self, major: Major, arg: u32) -> Self::Written {
        Writer::narrow(self, major, arg, &[])
    }

    fn float(&mut self, shortest: (u8, u64)) -> Self::Written {
        self.item(Head::float(shortest).as_bytes(), &[])
    }
}
