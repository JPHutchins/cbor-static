//! Items compared as the values they encode (RFC 8949 §5.6.1), however each was written: definite
//! or indefinite length, any argument width, strings in any chunks, floats of any width. A map's
//! pairs are compared in the order written.

use super::RawCbor;
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::wire::{Major, float, length};

/// Two items are equal when they are one value however each was written (RFC 8949 §5.6.1), a
/// map's pairs compared in the order written; [`RawCbor::as_bytes`] compares their encodings.
///
/// ```
/// let definite: cbor_static::RawCbor = cbor_static::from_slice(b"\x80")?;
/// let indefinite: cbor_static::RawCbor = cbor_static::from_slice(b"\x9f\xff")?;
/// assert_eq!(definite, indefinite);
/// assert_ne!(definite.as_bytes(), indefinite.as_bytes());
///
/// let reordered: cbor_static::RawCbor = cbor_static::from_slice(b"\xa2\x01\x01\x00\x00")?;
/// assert_ne!(cbor_static::from_slice::<cbor_static::RawCbor>(b"\xa2\x00\x00\x01\x01")?, reordered);
/// # Ok::<(), cbor_static::Error>(())
/// ```
impl PartialEq for RawCbor<'_> {
    fn eq(&self, other: &Self) -> bool {
        equal(self.as_bytes(), other.as_bytes())
    }
}

impl Eq for RawCbor<'_> {}

/// Whether the map keys `a` and `b` are one key.
///
/// # Errors
/// [`ErrorKind::Unsupported`] for maps of as many pairs that differ when compared in written
/// order: they may hold the same pairs in another order.
#[cfg(any(feature = "heapless", feature = "alloc"))]
#[inline(never)]
pub(crate) fn same(a: &[u8], b: &[u8]) -> Result<bool, ErrorKind> {
    match compared(a, b)? {
        Compared::Same => Ok(true),
        Compared::Differ => Ok(false),
        Compared::DifferInMap => Err(ErrorKind::Unsupported),
    }
}

/// Whether `a` and `b` are one value, maps compared in written order. An item the walk refuses is
/// equal only to its own bytes.
fn equal(a: &[u8], b: &[u8]) -> bool {
    compared(a, b).map_or_else(|_| a == b, |compared| matches!(compared, Compared::Same))
}

/// How two items compare in written order.
enum Compared {
    Same,
    Differ,
    /// They first differ inside a map of two pairs or more, so they might not with its pairs in
    /// another order.
    DifferInMap,
}

/// Walks the well-formed items `a` and `b` side by side. Each indefinite-length container's items
/// are read ahead to count them, so a byte is walked once more for each indefinite-length container
/// around it: at most 64 more, as no item decodes nested deeper (the decoder's skip refuses it).
fn compared(a: &[u8], b: &[u8]) -> Result<Compared, ErrorKind> {
    let (mut a, mut b) = (Walk::new(a), Walk::new(b));
    while a.pending > 0 {
        let in_map = a.map_ends_at.is_some();
        if !a.next()?.is(b.next()?) {
            return Ok(if in_map {
                Compared::DifferInMap
            } else {
                Compared::Differ
            });
        }
    }
    Ok(Compared::Same)
}

/// An item's value, as far as its head says, with a string's contents and a container's count.
#[derive(Clone, Copy)]
enum Value<'a> {
    Int(Major, u64),
    Float(u8, u64),
    Simple(u64),
    Tag(u64),
    String(Major, u64, Chunks<'a>),
    Container(Major, u64),
}

impl Value<'_> {
    fn is(self, other: Self) -> bool {
        match (self, other) {
            (Self::Float(info, arg), Self::Float(other_info, other_arg)) => {
                float::equivalent((info, arg), (other_info, other_arg))
            }
            (Self::String(major, len, chunks), Self::String(other_major, other_len, other)) => {
                (major, len) == (other_major, other_len) && chunks.bytes().eq(other.bytes())
            }
            (Self::Int(major, arg), Self::Int(other_major, other_arg))
            | (Self::Container(major, arg), Self::Container(other_major, other_arg)) => {
                (major, arg) == (other_major, other_arg)
            }
            (Self::Simple(arg), Self::Simple(other)) | (Self::Tag(arg), Self::Tag(other)) => {
                arg == other
            }
            _ => false,
        }
    }
}

/// A string's contents: whole, or the chunks of an indefinite-length string up to its break.
#[derive(Clone, Copy)]
struct Chunks<'a> {
    body: &'a [u8],
    chunked: bool,
}

impl<'a> Chunks<'a> {
    fn bytes(self) -> impl Iterator<Item = u8> + 'a {
        let (mut whole, mut input) = if self.chunked {
            (None, Input::new(self.body))
        } else {
            (Some(self.body), Input::new(&[]))
        };
        core::iter::from_fn(move || {
            whole.take().or_else(|| {
                input
                    .take_head()
                    .ok()
                    .flatten()
                    .filter(|header| !header.is_break())
                    .and_then(|header| input.take_exact(length(header.arg).ok()?))
            })
        })
        .flatten()
        .copied()
    }
}

/// One item's walk: the items still owed, the input after those taken, and, while a map of two
/// pairs or more is open, how many items are owed once the outermost one ends.
struct Walk<'a> {
    input: Input<'a>,
    pending: u64,
    map_ends_at: Option<u64>,
}

impl<'a> Walk<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self {
            input: Input::new(bytes),
            pending: 1,
            map_ends_at: None,
        }
    }

    /// The next item's value. A container's items follow it, and the break that ends an
    /// indefinite-length one is passed over, its count having been taken.
    fn next(&mut self) -> Result<Value<'a>, ErrorKind> {
        let header = loop {
            let header = self.input.take_head()?.ok_or(ErrorKind::UnexpectedEnd)?;
            if !header.is_break() {
                break header;
            }
        };
        self.pending -= 1;
        let value = match (header.major, header.indefinite()) {
            (Major::Uint | Major::Nint, _) => Value::Int(header.major, header.arg),
            (Major::Simple, _) if float::value(header.info, header.arg).is_some() => {
                Value::Float(header.info, header.arg)
            }
            (Major::Simple, _) => Value::Simple(header.arg),
            (Major::Tag, _) => {
                self.owe(1)?;
                Value::Tag(header.arg)
            }
            (Major::Bytes | Major::Text, false) => Value::String(
                header.major,
                header.arg,
                Chunks {
                    body: self
                        .input
                        .take_exact(length(header.arg)?)
                        .ok_or(ErrorKind::UnexpectedEnd)?,
                    chunked: false,
                },
            ),
            (Major::Bytes | Major::Text, true) => self.chunked(header.major)?,
            (Major::Array | Major::Map, indefinite) => {
                let count = if indefinite {
                    self.counted(header.major)?
                } else {
                    header.arg
                };
                if header.major == Major::Map && count > 1 {
                    self.map_ends_at = self.map_ends_at.or(Some(self.pending));
                }
                self.owe(items(header.major, count)?)?;
                Value::Container(header.major, count)
            }
        };
        self.map_ends_at = self.map_ends_at.filter(|&end| self.pending > end);
        Ok(value)
    }

    fn owe(&mut self, items: u64) -> Result<(), ErrorKind> {
        self.pending = self
            .pending
            .checked_add(items)
            .ok_or(ErrorKind::LimitExceeded)?;
        Ok(())
    }

    /// An indefinite-length string, taken to its break, its length the sum of its chunks'.
    fn chunked(&mut self, major: Major) -> Result<Value<'a>, ErrorKind> {
        let start = self.input.at;
        let mut len = 0u64;
        loop {
            let chunk = self.input.take_head()?.ok_or(ErrorKind::UnexpectedEnd)?;
            if chunk.is_break() {
                break;
            }
            self.input
                .take_exact(length(chunk.arg)?)
                .ok_or(ErrorKind::UnexpectedEnd)?;
            len = len.checked_add(chunk.arg).ok_or(ErrorKind::LimitExceeded)?;
        }
        Ok(Value::String(
            major,
            len,
            Chunks {
                body: self
                    .input
                    .span(start, self.input.at - start)
                    .ok_or(ErrorKind::UnexpectedEnd)?,
                chunked: true,
            },
        ))
    }

    /// The count of an indefinite-length array or map: its items up to its break, read ahead.
    fn counted(&self, major: Major) -> Result<u64, ErrorKind> {
        use super::codec::BREAK;
        use crate::engine::skip::item_len;

        let rest = self.input.rest();
        let mut at = 0;
        let mut taken = 0u64;
        while rest.get(at).is_some_and(|&initial| initial != BREAK) {
            at += item_len(rest.get(at..).unwrap_or_default())?;
            taken += 1;
        }
        Ok(match major {
            Major::Map => taken / 2,
            _ => taken,
        })
    }
}

/// The items a container of `count` holds: a map's pairs are two each.
fn items(major: Major, count: u64) -> Result<u64, ErrorKind> {
    match major {
        Major::Map => count.checked_mul(2).ok_or(ErrorKind::LimitExceeded),
        _ => Ok(count),
    }
}

#[cfg(all(test, any(feature = "heapless", feature = "alloc")))]
mod tests {
    use super::{equal, same};
    use crate::error::ErrorKind;

    /// One test per pair: `same` gives `$keys` both ways round, and `equal` `$values`.
    macro_rules! compared {
        ($($name:ident: $a:expr, $b:expr => $keys:expr, $values:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let (a, b): (&[u8], &[u8]) = ($a, $b);
                    assert_eq!((same(a, b), same(b, a)), ($keys, $keys));
                    assert_eq!((equal(a, b), equal(b, a)), ($values, $values));
                }
            )*
        };
    }

    const SAME: Result<bool, ErrorKind> = Ok(true);
    const DIFFER: Result<bool, ErrorKind> = Ok(false);
    const REORDERED: Result<bool, ErrorKind> = Err(ErrorKind::Unsupported);

    compared! {
        empty_definite_and_indefinite_arrays: b"\x80", b"\x9f\xff" => SAME, true;
        definite_and_indefinite_arrays: b"\x82\x01\x02", b"\x9f\x01\x02\xff" => SAME, true;
        nested_definite_and_indefinite_arrays: b"\x81\x9f\x00\xff", b"\x9f\x81\x00\xff" => SAME, true;
        definite_and_indefinite_maps: b"\xa1\x00\x01", b"\xbf\x00\x01\xff" => SAME, true;
        arrays_of_other_counts: b"\x9f\x00\xff", b"\x82\x00\x00" => DIFFER, false;
        arrays_nested_otherwise: b"\x82\x81\x00\x00", b"\x9f\x00\x81\x00\xff" => DIFFER, false;
        an_array_and_a_map: b"\x80", b"\xa0" => DIFFER, false;
        unsigned_widths: b"\x01", b"\x1b\x00\x00\x00\x00\x00\x00\x00\x01" => SAME, true;
        negative_widths: b"\x20", b"\x38\x00" => SAME, true;
        widths_inside_an_array: b"\x81\x01", b"\x81\x19\x00\x01" => SAME, true;
        unsigned_and_negative: b"\x00", b"\x20" => DIFFER, false;
        tag_number_widths: b"\xc1\x00", b"\xd9\x00\x01\x00" => SAME, true;
        tag_content_widths: b"\xc1\x00", b"\xc1\x18\x00" => SAME, true;
        other_tag_numbers: b"\xc1\x00", b"\xc2\x00" => DIFFER, false;
        tagged_and_untagged: b"\xc1\x00", b"\x00" => DIFFER, false;
        text_and_its_chunks: b"\x62ab", b"\x7f\x61a\x61b\xff" => SAME, true;
        bytes_and_their_chunks: b"\x42\x01\x02", b"\x5f\x41\x01\x40\x41\x02\xff" => SAME, true;
        empty_text_and_no_chunks: b"\x60", b"\x7f\xff" => SAME, true;
        string_length_widths: b"\x61a", b"\x78\x01a" => SAME, true;
        text_and_bytes: b"\x61a", b"\x41a" => DIFFER, false;
        texts_of_other_bytes: b"\x7f\x61a\xff", b"\x61b" => DIFFER, false;
        texts_of_other_lengths: b"\x7f\x61a\x61a\xff", b"\x61a" => DIFFER, false;
        float_widths: b"\xf9\x3c\x00", b"\xfb\x3f\xf0\x00\x00\x00\x00\x00\x00" => SAME, true;
        single_and_half: b"\xfa\x3f\x80\x00\x00", b"\xf9\x3c\x00" => SAME, true;
        negative_and_positive_zero: b"\xf9\x80\x00", b"\xfa\x00\x00\x00\x00" => SAME, true;
        other_floats: b"\xf9\x3c\x00", b"\xf9\x40\x00" => DIFFER, false;
        a_float_and_an_integer: b"\xf9\x3c\x00", b"\x01" => DIFFER, false;
        nans_of_one_significand: b"\xf9\x7e\x00", b"\xfb\x7f\xf8\x00\x00\x00\x00\x00\x00" => SAME, true;
        nans_of_either_sign: b"\xf9\xfe\x00", b"\xf9\x7e\x00" => SAME, true;
        nan_payloads_zero_extended: b"\xfa\x7f\xc0\x00\x01", b"\xfb\x7f\xf8\x00\x00\x20\x00\x00\x00" => SAME, true;
        nans_of_other_significands: b"\xf9\x7e\x01", b"\xf9\x7e\x00" => DIFFER, false;
        an_infinity_and_a_nan: b"\xf9\x7c\x00", b"\xf9\x7e\x00" => DIFFER, false;
        simple_values: b"\xf8\x20", b"\xf8\x20" => SAME, true;
        other_simple_values: b"\xf0", b"\xf1" => DIFFER, false;
        a_simple_value_and_an_integer: b"\xf4", b"\x14" => DIFFER, false;
        maps_of_other_counts: b"\xa1\x00\x00", b"\xa2\x00\x00\x01\x01" => DIFFER, false;
        maps_equal_in_order: b"\xa2\x00\x00\x9f\xff\x01", b"\xbf\x00\x00\x80\x01\xff" => SAME, true;
        maps_of_one_count_in_another_order: b"\xa2\x00\x00\x01\x01", b"\xa2\x01\x01\x00\x00" => REORDERED, false;
        a_difference_past_a_map_is_no_reordering: b"\x82\xa0\x00", b"\x82\xa0\x01" => DIFFER, false;
        a_difference_inside_a_nested_map: b"\x81\xa2\x00\x81\x00\x01\x01", b"\x81\xa2\x00\x81\x01\x01\x01" => REORDERED, false;
        one_pair_maps_of_other_keys: b"\xa1\x00\x00", b"\xa1\x01\x01" => DIFFER, false;
        one_pair_maps_of_other_nested_values: b"\xa1\x00\x81\x01", b"\xa1\x00\x81\x02" => DIFFER, false;
        a_difference_past_a_map_inside_an_array: b"\x83\xa0\xa1\x00\x00\x01", b"\x83\xa0\xa1\x00\x00\x02" => DIFFER, false;
    }
}
