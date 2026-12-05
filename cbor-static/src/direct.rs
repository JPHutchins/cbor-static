#![forbid(unsafe_code)]
//! Spike for #99, never merged: straight-line decoding and encoding of flat structs, as the derive
//! would generate them, over the engine's own head parser, skip and head writer.

use crate::engine::{Input, MAX_INDEFINITE, MAX_SAVED, bit, item_len, utf8};
use crate::error::ErrorKind;
use crate::wire::{FALSE, Head, Header, INDEFINITE, Major, NULL, TRUE, length};

pub trait Direct<'de>: Sized {
    /// # Errors
    /// Whenever the engine's `from_slice` would refuse the same input.
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind>;

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind>;
}

/// # Errors
/// As [`Direct::decode`], and [`ErrorKind::TrailingInput`] after the item.
pub fn from_slice<'de, T: Direct<'de>>(bytes: &'de [u8]) -> Result<T, ErrorKind> {
    let mut reader = Reader {
        input: Input::new(bytes),
    };
    let value = T::decode(&mut reader)?;
    if reader.input.rest().is_empty() {
        Ok(value)
    } else {
        Err(ErrorKind::TrailingInput)
    }
}

/// # Errors
/// As [`Direct::encode`].
pub fn to_slice<'de, T: Direct<'de>>(value: &T, out: &mut [u8]) -> Result<usize, ErrorKind> {
    let mut writer = Writer { out, at: 0 };
    value.encode(&mut writer)?;
    Ok(writer.at)
}

pub struct Reader<'de> {
    input: Input<'de>,
}

/// The elements or entries a container has left: a count, or until its break.
pub struct Items {
    left: Option<u64>,
}

/// A map key, as an integer-keyed struct reads it: any other key is only its head so far.
pub enum Key {
    Uint(u64),
    Nint(u64),
    Other(Header),
}

impl<'de> Reader<'de> {
    fn header(&mut self) -> Result<Header, ErrorKind> {
        self.input.take_head()?.ok_or(ErrorKind::UnexpectedEnd)
    }

    fn definite(&mut self, major: Major) -> Result<u64, ErrorKind> {
        match self.header()? {
            Header { major: read, info, arg } if read == major && info != INDEFINITE => Ok(arg),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    fn payload(&mut self, len: u64) -> Result<&'de [u8], ErrorKind> {
        self.input
            .take_exact(length(len)?)
            .ok_or(ErrorKind::UnexpectedEnd)
    }

    fn items(&mut self, major: Major) -> Result<Items, ErrorKind> {
        match self.header()? {
            Header { major: read, info: INDEFINITE, .. } if read == major => Ok(Items { left: None }),
            Header { major: read, arg, .. } if read == major => Ok(Items { left: Some(arg) }),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// # Errors
    /// A head of another type, or one the engine refuses.
    pub fn u64(&mut self) -> Result<u64, ErrorKind> {
        self.definite(Major::Uint)
    }

    /// # Errors
    /// As [`Reader::u64`], and [`ErrorKind::OutOfRange`].
    pub fn u32(&mut self) -> Result<u32, ErrorKind> {
        u32::try_from(self.u64()?).map_err(|_| ErrorKind::OutOfRange)
    }

    /// # Errors
    /// As [`Reader::u64`], and [`ErrorKind::OutOfRange`].
    pub fn i32(&mut self) -> Result<i32, ErrorKind> {
        match self.header()? {
            Header { major: Major::Uint, arg, .. } => i32::try_from(arg),
            Header { major: Major::Nint, arg, .. } => i32::try_from(arg).map(|n| -1 - n),
            _ => return Err(ErrorKind::TypeMismatch),
        }
        .map_err(|_| ErrorKind::OutOfRange)
    }

    /// # Errors
    /// As [`Reader::u64`].
    pub fn bool(&mut self) -> Result<bool, ErrorKind> {
        match self.header()? {
            Header { major: Major::Simple, info: FALSE, .. } => Ok(false),
            Header { major: Major::Simple, info: TRUE, .. } => Ok(true),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }

    /// # Errors
    /// As [`Reader::u32`].
    pub fn option_u32(&mut self) -> Result<Option<u32>, ErrorKind> {
        if self.input.rest().first() == Some(&((Major::Simple as u8) << 5 | NULL)) {
            self.header().map(|_| None)
        } else {
            self.u32().map(Some)
        }
    }

    /// # Errors
    /// As [`Reader::u64`], and [`ErrorKind::UnexpectedEnd`].
    pub fn bytes(&mut self) -> Result<&'de [u8], ErrorKind> {
        let len = self.definite(Major::Bytes)?;
        self.payload(len)
    }

    /// # Errors
    /// As [`Reader::bytes`], and [`ErrorKind::InvalidUtf8`].
    pub fn str(&mut self) -> Result<&'de str, ErrorKind> {
        let len = self.definite(Major::Text)?;
        core::str::from_utf8(self.payload(len)?).map_err(|_| ErrorKind::InvalidUtf8)
    }

    /// # Errors
    /// As [`Reader::u64`].
    pub fn array(&mut self) -> Result<Items, ErrorKind> {
        self.items(Major::Array)
    }

    /// # Errors
    /// As [`Reader::u64`].
    pub fn map(&mut self) -> Result<Items, ErrorKind> {
        self.items(Major::Map)
    }

    /// # Errors
    /// A head the engine refuses.
    pub fn key(&mut self) -> Result<Key, ErrorKind> {
        Ok(match self.header()? {
            Header { major: Major::Uint, arg, .. } => Key::Uint(arg),
            Header { major: Major::Nint, arg, .. } => Key::Nint(arg),
            header => Key::Other(header),
        })
    }

    /// Skips the rest of an unknown entry: the rest of its key, then its value.
    ///
    /// # Errors
    /// As the engine's skip.
    pub fn skip_entry(&mut self, key: Key) -> Result<(), ErrorKind> {
        if let Key::Other(header) = key {
            Walk::skip(&mut self.input, header)?;
        }
        let header = self.header()?;
        Walk::skip(&mut self.input, header)
    }

    /// Refuses an entry no field claims, under `deny_unknown_fields`.
    ///
    /// # Errors
    /// [`ErrorKind::UnknownField`].
    pub fn refuse(&mut self, _: Key) -> Result<(), ErrorKind> {
        Err(ErrorKind::UnknownField)
    }

    /// The index in `keys` of the map's next claimed entry, or `None` past its last. An entry no
    /// key claims goes to `unknown`.
    ///
    /// # Errors
    /// [`ErrorKind::DuplicateKey`] for a key read twice, or as `unknown`.
    pub fn field(
        &mut self,
        entries: &mut Items,
        keys: &[i64],
        seen: &mut u64,
        unknown: fn(&mut Self, Key) -> Result<(), ErrorKind>,
    ) -> Result<Option<usize>, ErrorKind> {
        while entries.next(self)? {
            let key = self.key()?;
            match keys.iter().position(|&known| key.is(known)) {
                Some(index) => {
                    let flag = bit(u8::try_from(index).map_err(|_| ErrorKind::Unsupported)?);
                    if *seen & flag != 0 {
                        return Err(ErrorKind::DuplicateKey);
                    }
                    *seen |= flag;
                    return Ok(Some(index));
                }
                None => unknown(self, key)?,
            }
        }
        Ok(None)
    }

    /// Fills `slot` with `value` the first time its key is read.
    ///
    /// # Errors
    /// [`ErrorKind::DuplicateKey`].
    pub fn once<T>(slot: &mut Option<T>, value: T) -> Result<(), ErrorKind> {
        match slot.replace(value) {
            None => Ok(()),
            Some(_) => Err(ErrorKind::DuplicateKey),
        }
    }
}

impl Key {
    fn is(&self, key: i64) -> bool {
        match *self {
            Self::Uint(arg) => u64::try_from(key) == Ok(arg),
            Self::Nint(arg) => key < 0 && key.unsigned_abs() - 1 == arg,
            Self::Other(_) => false,
        }
    }
}

/// The engine's skip without its resumability: one item over a contiguous slice, with the same
/// counts, limits and refusals.
struct Walk {
    pending: u64,
    levels: u8,
    maps: u64,
    indefinite: u64,
    saved: [u64; MAX_SAVED],
    saved_len: u8,
}

impl Walk {
    fn skip(input: &mut Input, first: Header) -> Result<(), ErrorKind> {
        let mut walk = Self {
            pending: 1,
            levels: 0,
            maps: 0,
            indefinite: 0,
            saved: [0; MAX_SAVED],
            saved_len: 0,
        };
        let mut header = first;
        loop {
            walk.header(input, header)?;
            if walk.pending == 0 && walk.levels == 0 {
                return Ok(());
            }
            header = input.take_head()?.ok_or(ErrorKind::NeedContiguous)?;
        }
    }

    fn header(&mut self, input: &mut Input, header: Header) -> Result<(), ErrorKind> {
        if header.is_break() {
            return self.close();
        }
        self.pending = match self.pending {
            0 if self.maps & 1 == 1 => 1,
            pending => pending.saturating_sub(1),
        };
        match (header.major, header.indefinite()) {
            (Major::Uint | Major::Nint | Major::Simple, _) => Ok(()),
            (Major::Tag, _) => self.add(1),
            (Major::Bytes | Major::Text, false) => string(input, header),
            (Major::Bytes | Major::Text, true) => chunks(input, header.major),
            (Major::Array, false) => self.add(header.arg),
            (Major::Map, false) => self.add(header.arg.checked_mul(2).ok_or(ErrorKind::LimitExceeded)?),
            (Major::Array | Major::Map, true) => self.open(header.major == Major::Map),
        }
    }

    fn add(&mut self, items: u64) -> Result<(), ErrorKind> {
        self.pending = self.pending.checked_add(items).ok_or(ErrorKind::LimitExceeded)?;
        Ok(())
    }

    fn open(&mut self, map: bool) -> Result<(), ErrorKind> {
        if self.levels == MAX_INDEFINITE {
            return Err(ErrorKind::LimitExceeded);
        }
        let level = bit(self.levels);
        if self.pending > 0 {
            *self
                .saved
                .get_mut(usize::from(self.saved_len))
                .ok_or(ErrorKind::LimitExceeded)? = self.pending;
            self.saved_len += 1;
            self.indefinite |= level;
        } else {
            self.indefinite &= !level;
        }
        self.maps = self.maps << 1 | u64::from(map);
        self.levels += 1;
        self.pending = 0;
        Ok(())
    }

    fn close(&mut self) -> Result<(), ErrorKind> {
        if self.levels == 0 || self.pending != 0 {
            return Err(ErrorKind::NotWellFormed);
        }
        self.levels -= 1;
        self.maps >>= 1;
        self.pending = if self.indefinite & bit(self.levels) == 0 {
            0
        } else {
            self.saved_len -= 1;
            self.saved.get(usize::from(self.saved_len)).copied().unwrap_or(0)
        };
        Ok(())
    }
}

/// A definite string's payload, whose text must be UTF-8.
fn string(input: &mut Input, header: Header) -> Result<(), ErrorKind> {
    let payload = input
        .take_exact(length(header.arg)?)
        .ok_or(ErrorKind::NeedContiguous)?;
    if header.major == Major::Text {
        utf8(payload)?;
    }
    Ok(())
}

/// An indefinite string's definite chunks of its own major type, up to its break.
fn chunks(input: &mut Input, major: Major) -> Result<(), ErrorKind> {
    loop {
        let chunk = input.take_head()?.ok_or(ErrorKind::NeedContiguous)?;
        match (chunk.is_break(), chunk.major == major && !chunk.indefinite()) {
            (true, _) => return Ok(()),
            (false, true) => string(input, chunk)?,
            (false, false) => return Err(ErrorKind::NotWellFormed),
        }
    }
}

/// The engine's skip, for the tests that hold [`Walk`] to it.
///
/// # Errors
/// As the engine's skip.
pub fn engine_item_len(bytes: &[u8]) -> Result<usize, ErrorKind> {
    item_len(bytes)
}

/// [`Walk`]'s length of the one item `bytes` starts with.
///
/// # Errors
/// As the engine's skip.
pub fn item_length(bytes: &[u8]) -> Result<usize, ErrorKind> {
    let mut input = Input::new(bytes);
    let header = input.take_head()?.ok_or(ErrorKind::NeedContiguous)?;
    Walk::skip(&mut input, header)?;
    Ok(input.at)
}

impl Items {
    /// Whether the container has another element, taking the break that ends an indefinite one.
    ///
    /// # Errors
    /// As [`Reader::u64`].
    pub fn next(&mut self, reader: &mut Reader) -> Result<bool, ErrorKind> {
        match &mut self.left {
            Some(0) => Ok(false),
            Some(left) => {
                *left -= 1;
                Ok(true)
            }
            None if reader.input.rest().first() == Some(&0xff) => {
                reader.header()?;
                self.left = Some(0);
                Ok(false)
            }
            None => Ok(true),
        }
    }

    /// The next element as a required field.
    ///
    /// # Errors
    /// [`ErrorKind::MissingField`] past the last element, or as `read`.
    pub fn required<'de, T>(
        &mut self,
        reader: &mut Reader<'de>,
        read: fn(&mut Reader<'de>) -> Result<T, ErrorKind>,
    ) -> Result<T, ErrorKind> {
        if self.next(reader)? {
            read(reader)
        } else {
            Err(ErrorKind::MissingField)
        }
    }

    /// The next element as an optional field, `None` past the last element.
    ///
    /// # Errors
    /// As `read`.
    pub fn optional<'de, T>(
        &mut self,
        reader: &mut Reader<'de>,
        read: fn(&mut Reader<'de>) -> Result<Option<T>, ErrorKind>,
    ) -> Result<Option<T>, ErrorKind> {
        if self.next(reader)? {
            read(reader)
        } else {
            Ok(None)
        }
    }

    /// Ends a positional struct, which takes no elements beyond its fields.
    ///
    /// # Errors
    /// [`ErrorKind::TypeMismatch`] for another element.
    pub fn finish(mut self, reader: &mut Reader) -> Result<(), ErrorKind> {
        if self.next(reader)? {
            Err(ErrorKind::TypeMismatch)
        } else {
            Ok(())
        }
    }
}

pub struct Writer<'o> {
    out: &'o mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) -> Result<(), ErrorKind> {
        let end = self.at.checked_add(bytes.len()).ok_or(ErrorKind::BufferTooSmall)?;
        self.out
            .get_mut(self.at..end)
            .ok_or(ErrorKind::BufferTooSmall)?
            .copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }

    fn head(&mut self, major: Major, arg: u64) -> Result<(), ErrorKind> {
        self.put(Head::new(major, arg).as_bytes())
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn u64(&mut self, value: u64) -> Result<(), ErrorKind> {
        self.head(Major::Uint, value)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn u32(&mut self, value: u32) -> Result<(), ErrorKind> {
        self.u64(u64::from(value))
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn i32(&mut self, value: i32) -> Result<(), ErrorKind> {
        match u64::try_from(value) {
            Ok(positive) => self.head(Major::Uint, positive),
            Err(_) => self.head(Major::Nint, u64::from(value.unsigned_abs() - 1)),
        }
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn bool(&mut self, value: bool) -> Result<(), ErrorKind> {
        self.put(&[(Major::Simple as u8) << 5 | if value { TRUE } else { FALSE }])
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn option_u32(&mut self, value: Option<u32>) -> Result<(), ErrorKind> {
        match value {
            Some(value) => self.u32(value),
            None => self.put(&[(Major::Simple as u8) << 5 | NULL]),
        }
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn bytes(&mut self, value: &[u8]) -> Result<(), ErrorKind> {
        self.head(Major::Bytes, value.len() as u64)?;
        self.put(value)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn str(&mut self, value: &str) -> Result<(), ErrorKind> {
        self.head(Major::Text, value.len() as u64)?;
        self.put(value.as_bytes())
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn array(&mut self, len: u64) -> Result<(), ErrorKind> {
        self.head(Major::Array, len)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn map(&mut self, len: u64) -> Result<(), ErrorKind> {
        self.head(Major::Map, len)
    }

    /// # Errors
    /// [`ErrorKind::BufferTooSmall`].
    pub fn key(&mut self, key: i64) -> Result<(), ErrorKind> {
        match u64::try_from(key) {
            Ok(positive) => self.head(Major::Uint, positive),
            Err(_) => self.head(Major::Nint, key.unsigned_abs() - 1),
        }
    }
}
