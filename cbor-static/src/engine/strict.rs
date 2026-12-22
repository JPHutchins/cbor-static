//! The `Strict` profile: a decoder with it accepts only what RFC 8949 §4.2.1's deterministic
//! encoding writes, and no entry a field does not claim. Its checks are reached only through
//! [`STRICT`], which only `Decoder::new_strict` names, so firmware without it links none.

use core::mem::MaybeUninit;

use super::decode::claim_tag;
use crate::error::ErrorKind;
#[cfg(any(feature = "heapless", feature = "alloc"))]
use crate::schema::EncKind;
use crate::schema::Layout;
use crate::stack::Frame;
use crate::wire::Header;

/// One check per place `Strict` looks. Each rejects with [`ErrorKind::NotDeterministic`], or, for
/// an entry no field claims, [`ErrorKind::UnknownField`].
#[derive(Debug)]
pub struct StrictOps {
    /// Every head read, which it parses.
    pub(super) head: fn(&[u8]) -> Result<Header, ErrorKind>,
    /// The field a map's frame takes next.
    pub(super) order: fn(&Layout, &Frame, u8) -> Result<(), ErrorKind>,
    /// A bignum's magnitude, from this many digits.
    pub(super) bignum: fn(u128, usize) -> Result<(), ErrorKind>,
    /// An entry the top frame of a depth does not claim.
    pub(super) unknown: fn(&mut [MaybeUninit<Frame>], u8) -> Result<(), ErrorKind>,
    /// A map held whole in this chunk, of a count of entries.
    pub(super) sorted: fn(&[u8], u64) -> Result<(), ErrorKind>,
    /// A raw item, whole: its every head, and the key order of its every map.
    pub(super) raw: fn(&[u8]) -> Result<(), ErrorKind>,
    /// Two keys a map decoded, of one kind, whose encodings must rise bytewise; with the frames
    /// free above the map, which encoding them needs.
    #[cfg(any(feature = "heapless", feature = "alloc"))]
    pub(super) keys: Keys,
}

#[cfg(any(feature = "heapless", feature = "alloc"))]
type Keys =
    fn(&'static EncKind, *const u8, *const u8, &mut [MaybeUninit<Frame>]) -> Result<(), ErrorKind>;

pub static STRICT: StrictOps = StrictOps {
    head,
    order,
    bignum,
    unknown: claim_tag,
    sorted,
    raw,
    #[cfg(any(feature = "heapless", feature = "alloc"))]
    keys,
};

pub(crate) fn head(bytes: &[u8]) -> Result<Header, ErrorKind> {
    use crate::wire::{Head, INDEFINITE, Major, float, parse};

    let header = parse(bytes)?;
    deterministic(match (header.major, header.info) {
        (Major::Simple, INDEFINITE) => true,
        (_, INDEFINITE) => false,
        (Major::Simple, float::HALF | float::SINGLE | float::DOUBLE) => {
            float::deterministic(header.info, header.arg)
        }
        (Major::Simple, _) => true,
        (major, _) => bytes.len() == Head::new(major, header.arg).as_bytes().len(),
    })
    .map(|()| header)
}

fn order(layout: &Layout, frame: &Frame, field: u8) -> Result<(), ErrorKind> {
    deterministic(frame.seen == 0 || layout.name_item(frame.field) < layout.name_item(field))
}

/// More digits than a `u64` holds, the first of them not zero.
pub(crate) fn bignum(magnitude: u128, digits: usize) -> Result<(), ErrorKind> {
    deterministic(
        digits > size_of::<u64>()
            && u32::try_from(digits)
                .is_ok_and(|digits| digits == magnitude.bit_width().div_ceil(u8::BITS)),
    )
}

fn sorted(bytes: &[u8], count: u64) -> Result<(), ErrorKind> {
    use super::skip::item_len;

    (0..count)
        .try_fold((0, [].as_slice()), |(at, previous), _| {
            let rest = bytes.get(at..).unwrap_or(&[]);
            let key = rest.get(..item_len(rest)?).unwrap_or(&[]);
            deterministic(previous < key)?;
            Ok((
                at + key.len() + item_len(rest.get(key.len()..).unwrap_or(&[]))?,
                key,
            ))
        })
        .map(|_| ())
}

pub(crate) fn raw(item: &[u8]) -> Result<(), ErrorKind> {
    use crate::wire::{Major, header_len};

    let mut at = 0;
    while let Some(rest) = item.get(at..).filter(|rest| !rest.is_empty()) {
        let len = header_len(*rest.first().ok_or(ErrorKind::NeedContiguous)?)?;
        let header = head(rest.get(..len).ok_or(ErrorKind::NeedContiguous)?)?;
        at += len
            + match header.major {
                Major::Map => {
                    sorted(rest.get(len..).unwrap_or(&[]), header.arg)?;
                    0
                }
                Major::Bytes | Major::Text => {
                    usize::try_from(header.arg).map_err(|_| ErrorKind::LimitExceeded)?
                }
                Major::Uint | Major::Nint | Major::Simple | Major::Tag | Major::Array => 0,
            };
    }
    Ok(())
}

/// Encodes both keys a byte at a time, each on half the free frames, and compares as they go.
#[cfg(any(feature = "heapless", feature = "alloc"))]
fn keys(
    kind: &'static EncKind,
    earlier: *const u8,
    later: *const u8,
    frames: &mut [MaybeUninit<Frame>],
) -> Result<(), ErrorKind> {
    super::encode::bytewise(kind, earlier, later, frames, None)
        .and_then(|order| deterministic(order.is_lt()))
}

fn deterministic(holds: bool) -> Result<(), ErrorKind> {
    holds.then_some(()).ok_or(ErrorKind::NotDeterministic)
}

#[cfg(test)]
mod tests {
    use crate::error::ErrorKind;
    use crate::keys::{Key, field, names, names_len};
    use crate::schema::Layout;
    use crate::stack::Frame;

    #[test]
    fn heads_must_take_their_preferred_length_and_be_definite() {
        use super::head;

        let cases: [(&[u8], bool); 12] = [
            (b"\x17", true),
            (b"\x18\x17", false),
            (b"\x18\x18", true),
            (b"\x19\x00\xff", false),
            (b"\x39\x01\x00", true),
            (b"\x7a\x00\x00\x00\x01", false),
            (b"\x9b\x00\x00\x00\x01\x00\x00\x00\x00", true),
            (b"\xd8\x02", false),
            (b"\x5f", false),
            (b"\xbf", false),
            (b"\xf8\x20", true),
            (b"\xff", true),
        ];
        for (bytes, accepted) in cases {
            assert_eq!(
                head(bytes).map(|_| ()),
                if accepted {
                    Ok(())
                } else {
                    Err(ErrorKind::NotDeterministic)
                },
                "{bytes:x?}"
            );
        }
    }

    const KEYS: &[Key] = &[Key::Int(-1), Key::Int(24), Key::Text("b"), Key::Text("aa")];
    const NAMES: [u8; names_len(KEYS)] = names(KEYS);
    const LAYOUT: Layout = Layout {
        names: &NAMES,
        fields: &[
            field(KEYS, 0, 0, false),
            field(KEYS, 1, 0, false),
            field(KEYS, 2, 0, false),
            field(KEYS, 3, 0, false),
        ],
    };

    /// A map's frame after `previous`, if any.
    fn after(previous: Option<u8>) -> Frame {
        use crate::engine::bit;
        use crate::stack::Phase;

        Frame {
            remaining: 0,
            seen: previous.map_or(0, bit),
            desc: core::ptr::null(),
            base: core::ptr::null_mut(),
            field: previous.unwrap_or(0),
            phase: Phase::Key,
        }
    }

    #[test]
    fn keys_rise_bytewise_by_their_encoding_head_included() {
        use super::order;

        assert_eq!(order(&LAYOUT, &after(None), 3), Ok(()));
        for (previous, field) in [(1, 0), (1, 2), (0, 2), (2, 3), (1, 3)] {
            assert_eq!(order(&LAYOUT, &after(Some(previous)), field), Ok(()));
            assert_eq!(
                order(&LAYOUT, &after(Some(field)), previous),
                Err(ErrorKind::NotDeterministic)
            );
        }
        assert_eq!(
            order(&LAYOUT, &after(Some(2)), 2),
            Err(ErrorKind::NotDeterministic)
        );
    }

    #[test]
    fn a_bignum_has_no_leading_zero_and_outgrows_64_bits() {
        use super::bignum;

        let cases: [(u128, usize, bool); 7] = [
            (0, 0, false),
            (1, 1, false),
            (u64::MAX.into(), 8, false),
            (u64::MAX.into(), 9, false),
            (1 << 64, 9, true),
            (1 << 64, 10, false),
            (u128::MAX, 16, true),
        ];
        for (magnitude, digits, accepted) in cases {
            assert_eq!(
                bignum(magnitude, digits).is_ok(),
                accepted,
                "{magnitude:x} of {digits}"
            );
        }
    }

    #[test]
    fn a_whole_map_has_rising_keys() {
        use super::sorted;

        let cases: [(u64, &[u8], Result<(), ErrorKind>); 6] = [
            (0, b"", Ok(())),
            (3, b"\x18\x18\x01\x61b\x02\x62aa\x03", Ok(())),
            (2, b"\x62aa\x01\x61b\x02", Err(ErrorKind::NotDeterministic)),
            (2, b"\x61b\x01\x61b\x02", Err(ErrorKind::NotDeterministic)),
            (2, b"\x61a\x82\x01\x02\x61b\xa1\x00\x00", Ok(())),
            (2, b"\x61a\x01\x61b", Err(ErrorKind::NeedContiguous)),
        ];
        for (count, bytes, expected) in cases {
            assert_eq!(sorted(bytes, count), expected, "{bytes:x?}");
        }
    }
}
