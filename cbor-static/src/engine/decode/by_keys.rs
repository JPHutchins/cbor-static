//! Untagged enums that tell their map variants apart by the keys a map holds (`by_keys`). Any other
//! head picks its variant by lead, as an untagged enum's does. A map head is scanned whole in the
//! current chunk, so these enums need contiguous input: the first map variant whose payload names
//! every required key, and, unless it accepts any key, every key present, decodes the map from its
//! head. After the leads, the layout's names hold each variant's [`MapKeys`] byte.

use core::mem::MaybeUninit;

use super::untagged::{UNTAGGED, decoded, dispatched, starts_narrow, starts_wide};
use super::{Begin, DecOps, Flow, State, entries};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::{DecKind, DecVariant, Layout};
use crate::stack::Frame;
use crate::wire::{Header, Major};

pub static UNTAGGED_KEYS: DecOps = DecOps {
    value: Begin::Header(value),
    ..UNTAGGED
};

pub static UNTAGGED_KEYS_TAGS: DecOps = DecOps {
    value: Begin::Header(by_tags),
    ..UNTAGGED
};

/// What a variant's map accepts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum MapKeys {
    /// It does not start with a map.
    Unkeyed,
    /// Its payload's keys, and any other.
    Open,
    /// Its payload's keys alone.
    Closed,
}

fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    keyed::<true>(state, frames, input, header)
}

/// [`value`] for a layout of whole leads.
fn by_tags(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    keyed::<false>(state, frames, input, header)
}

fn keyed<const NARROW: bool>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    match header.major {
        Major::Map => decoded(
            state,
            frames,
            input,
            header,
            (
                layout,
                variants,
                fitting(
                    (layout, variants, stride::<NARROW>()),
                    entries(header)?,
                    input.rest(),
                )?,
            ),
        ),
        _ if NARROW => dispatched(state, frames, input, header, starts_narrow),
        _ => dispatched(state, frames, input, header, starts_wide),
    }
}

/// The bytes of each variant's lead in the layout's names.
pub(in crate::engine) const fn stride<const NARROW: bool>() -> usize {
    use crate::lead::{Lead, Narrow};

    if NARROW {
        Narrow::ENCODED_LEN
    } else {
        Lead::WIDE_LEN
    }
}

/// The first map variant that the map of `count` entries in `bytes` fits.
pub(in crate::engine) fn fitting(
    (layout, variants, stride): (&Layout, &[DecVariant], usize),
    count: u64,
    bytes: &[u8],
) -> Result<u8, ErrorKind> {
    (0..variants.len())
        .filter_map(|index| u8::try_from(index).ok())
        .filter_map(|variant| {
            key_set((layout, variants, stride), variant)
                .map(|set| fits(set, count, bytes).map(|fit| fit.then_some(variant)))
        })
        .find_map(Result::transpose)
        .unwrap_or(Err(ErrorKind::TypeMismatch))
}

/// A map variant's keys: its payload's layout and kinds, and whether it accepts any other key.
#[derive(Clone, Copy)]
pub(in crate::engine) struct KeySet {
    pub layout: &'static Layout,
    pub kinds: &'static [&'static DecKind],
    pub open: bool,
}

pub(in crate::engine) fn key_set(
    (layout, variants, stride): (&Layout, &[DecVariant], usize),
    variant: u8,
) -> Option<KeySet> {
    let open = match layout
        .names
        .get(variants.len() * stride + usize::from(variant))
        .copied()?
    {
        byte if byte == MapKeys::Open as u8 => true,
        byte if byte == MapKeys::Closed as u8 => false,
        _ => return None,
    };
    match variants.get(usize::from(variant))?.payload? {
        DecKind::Struct { layout, kinds, .. } => Some(KeySet {
            layout,
            kinds,
            open,
        }),
        _ => None,
    }
}

/// Whether the map of `count` entries in `bytes` holds every key `set` requires, and no key it
/// does not accept.
fn fits(set: KeySet, count: u64, bytes: &[u8]) -> Result<bool, ErrorKind> {
    holds(set, || keys(count, bytes))
}

/// Whether the keys `keys` yields, each time it is called, are every key `set` requires and none
/// it does not accept; the first key `set` cannot match is its error.
pub(in crate::engine) fn holds<'k, K: Iterator<Item = Result<&'k [u8], ErrorKind>>>(
    set: KeySet,
    keys: impl Fn() -> K,
) -> Result<bool, ErrorKind> {
    keys()
        .try_fold(true, |fit, key| {
            Ok::<_, ErrorKind>((named(set, key?)?.is_some() || set.open) && fit)
        })
        .and_then(|accepted| {
            required(set).try_fold(accepted, |fit, field| {
                keys()
                    .try_fold(false, |found, key| {
                        Ok::<_, ErrorKind>(named(set, key?)? == Some(field) || found)
                    })
                    .map(|found| fit && found)
            })
        })
}

/// The entries of `set` the map must hold: those with no default.
fn required(set: KeySet) -> impl Iterator<Item = u8> {
    (0..set.kinds.len())
        .filter_map(|field| u8::try_from(field).ok())
        .filter(move |&field| {
            set.kinds
                .get(usize::from(field))
                .is_some_and(|kind| kind.default_fn().is_none())
                && !reserved(set.layout.name_item(field))
        })
}

/// The entry of `set` the key item `key` names, matched as the payload's own map decoder matches
/// it; a `skip`ped or `other` field's name is no key's.
fn named(set: KeySet, key: &[u8]) -> Result<Option<u8>, ErrorKind> {
    use super::map::{heads, item_index};
    use crate::engine::text::KeyMatch;

    let mut input = Input::new(key);
    let head = input.take_head()?.ok_or(ErrorKind::NeedContiguous)?;
    let field = match (head.major, head.indefinite()) {
        (Major::Text, false) if texts(set.layout) => {
            let mut matched = KeyMatch::start(set.layout, head.arg).excluding(heads(set.layout));
            matched.feed(set.layout, input.rest());
            matched.finish()?
        }
        (Major::Text, true) if texts(set.layout) => return Err(ErrorKind::Unsupported),
        (Major::Uint | Major::Nint, _) => item_index(set.layout, head),
        _ => None,
    };
    Ok(field.filter(|&field| !reserved(set.layout.name_item(field))))
}

/// Whether `layout` names an entry by a text, so that its map decoder matches text keys.
fn texts(layout: &Layout) -> bool {
    (0..layout.fields.len())
        .filter_map(|field| u8::try_from(field).ok())
        .map(|field| layout.name_item(field))
        .any(|name| {
            !reserved(name)
                && name
                    .first()
                    .is_some_and(|&initial| Major::of(initial) == Major::Text)
        })
}

/// Each key item of the map of `count` entries in `bytes`, after its head.
fn keys(count: u64, bytes: &[u8]) -> impl Iterator<Item = Result<&[u8], ErrorKind>> {
    use crate::engine::skip::item_len;
    use crate::wire::UNTIL_BREAK;

    let (mut at, mut left) = (0, count);
    core::iter::from_fn(move || {
        if left == 0 {
            return None;
        }
        let entry = (|| {
            let key = Input::new(bytes.get(at..).unwrap_or(&[]))
                .take_head()?
                .ok_or(ErrorKind::NeedContiguous)?;
            match (left, key.is_break()) {
                (UNTIL_BREAK, true) => return Ok(None),
                (UNTIL_BREAK, false) => {}
                _ => left -= 1,
            }
            let value = at + item_len(bytes.get(at..).unwrap_or(&[]))?;
            let key = bytes.get(at..value).ok_or(ErrorKind::NeedContiguous)?;
            at = value + item_len(bytes.get(value..).unwrap_or(&[]))?;
            Ok(Some(key))
        })();
        match entry {
            Ok(None) => {
                left = 0;
                None
            }
            Ok(Some(key)) => Some(Ok(key)),
            Err(error) => {
                left = 0;
                Some(Err(error))
            }
        }
    })
}

/// Whether `name` is a `skip`ped or an `other` field's.
pub(in crate::engine) fn reserved(name: &[u8]) -> bool {
    use crate::keys::{Key, names, names_len};

    const OTHER: [u8; names_len(&[Key::Other])] = names(&[Key::Other]);
    const SKIPPED: [u8; names_len(&[Key::Skipped])] = names(&[Key::Skipped]);
    name == OTHER || name == SKIPPED
}

#[cfg(test)]
mod tests {
    use std::vec;
    use std::vec::Vec;

    use super::keys;
    use crate::error::ErrorKind;
    use crate::wire::UNTIL_BREAK;

    fn walked(count: u64, bytes: &[u8]) -> Result<Vec<&[u8]>, ErrorKind> {
        keys(count, bytes).collect()
    }

    #[test]
    fn a_counted_maps_keys_are_each_entrys_first_item() {
        assert_eq!(
            walked(2, b"\x61a\x82\x01\x02\x18\x05\x61x"),
            Ok(vec![&b"\x61a"[..], &b"\x18\x05"[..]])
        );
    }

    #[test]
    fn an_indefinite_maps_keys_end_at_its_break() {
        assert_eq!(
            walked(UNTIL_BREAK, b"\x61a\x01\xff\x61b\x02"),
            Ok(vec![&b"\x61a"[..]])
        );
    }

    #[test]
    fn a_map_cut_inside_a_value_needs_contiguous_input() {
        assert_eq!(walked(1, b"\x61a\x82\x01"), Err(ErrorKind::NeedContiguous));
    }

    #[test]
    fn a_map_cut_before_a_key_needs_contiguous_input() {
        assert_eq!(walked(2, b"\x61a\x01"), Err(ErrorKind::NeedContiguous));
    }
}
