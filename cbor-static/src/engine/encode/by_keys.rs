//! Untagged enums whose decoder tells their map variants apart by keys (`by_keys`): a map variant
//! is written only when it is the first variant that accepts the keys it writes, since a decoder
//! gives the map to the first, or stops at a key a variant before it cannot match. Otherwise it is
//! refused before anything is written. The keys a variant accepts are read from the enum's
//! decoder.
#![expect(
    clippy::cast_ptr_alignment,
    reason = "a captured entry's address is its collection's element, at its stride"
)]

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::option::frameless;
use super::{Child, EncOps, State, field_addr, present};
use crate::engine::FieldPtrFn;
use crate::engine::decode::{KeySet, holds, key_set, reserved, stride};
use crate::error::ErrorKind;
use crate::schema::{DecKind, Decode, EncKind, Layout};
use crate::stack::Frame;

/// The encode ops of a `by_keys` enum `T`, whose decoder's layout holds narrow leads if `NARROW`.
pub struct KeysEncoding<T, const NARROW: bool>(PhantomData<fn() -> T>);

impl<T: Decode<'static>, const NARROW: bool> KeysEncoding<T, NARROW> {
    pub const OPS: EncOps = EncOps {
        open: open::<T, NARROW>,
        next: frameless,
    };
}

fn open<T: Decode<'static>, const NARROW: bool>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    unclaimed(state, frames, (kind, T::DECODE, stride::<NARROW>()), at)
}

/// Opens the variant's payload as an untagged enum does, unless a variant before it accepts the
/// keys of the map it writes. One body serves every enum.
#[inline(never)]
fn unclaimed(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    (kind, decoder, stride): (&'static EncKind, &'static DecKind, usize),
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    use super::stopped::stop;

    let (
        EncKind::Enum { index, .. },
        DecKind::Enum {
            layout, variants, ..
        },
    ) = (kind, decoder)
    else {
        return Err(ErrorKind::Unsupported);
    };
    let variant = unsafe { index(at) };
    let child = super::untagged::open(state, frames, kind, at)?;
    match child {
        Some(payload)
            if key_set((layout, variants, stride), variant).is_some_and(|own| {
                accepts(own, &payload) != Ok(true)
                    || (0..variant)
                        .filter_map(|earlier| key_set((layout, variants, stride), earlier))
                        .any(|set| accepts(set, &payload) != Ok(false))
            }) =>
        {
            Err(stop(state, &ErrorKind::OutOfRange))
        }
        Some(_) | None => Ok(child),
    }
}

/// Whether `set` holds every key `payload` writes, unless it accepts any, and each it requires; a
/// key `set` cannot match is the error a decoder would stop at.
fn accepts(set: KeySet, payload: &Child) -> Result<bool, ErrorKind> {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = payload.kind
    else {
        return Ok(false);
    };
    holds(set, || {
        written((layout, kinds, *field_ptr), payload.at).map(Ok)
    })
}

/// The key of each entry the struct at `base` writes: its present fields', and in place of its
/// `other` field, each captured entry's.
fn written<'v>(
    (layout, kinds, field_ptr): (
        &'static Layout,
        &'static [&'static EncKind],
        Option<FieldPtrFn>,
    ),
    base: *const u8,
) -> impl Iterator<Item = &'v [u8]> {
    use crate::engine::RawEntry;
    use crate::keys::other_field;

    let other = other_field(layout).filter(|&other| present(layout, kinds, field_ptr, base, other));
    let fields = (0..kinds.len())
        .filter_map(|field| u8::try_from(field).ok())
        .filter(move |&field| present(layout, kinds, field_ptr, base, field))
        .map(|field| layout.name_item(field))
        .filter(|name| !reserved(name));
    let captured = other
        .and_then(|other| match kinds.get(usize::from(other)) {
            Some(EncKind::Seq { view, stride, .. }) => Some((
                unsafe { view(field_addr(layout, field_ptr, base, other)) },
                *stride,
            )),
            _ => None,
        })
        .into_iter()
        .flat_map(|((first, len), stride)| {
            (0..len).map(move |at| {
                unsafe { &*first.wrapping_add(at * stride).cast::<RawEntry<'v>>() }
                    .key
                    .as_bytes()
            })
        });
    fields.chain(captured)
}
