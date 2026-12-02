//! A keyed enum's variant `V` as an entry of a map that flattens the enum `E`, or an `Option` of it:
//! present only while `E` holds variant `V`, and holding that variant's payload.

use core::marker::PhantomData;
use core::ptr;
use core::slice;

use super::decode::CHOSEN;
use super::encode::{OPTION, payload_at};
use super::glue::{drop_fn, some, some_ptr};
use super::leaf::none;
use crate::schema::{DecKind, DecVariant, Decode, EncKind, Encode, FieldLayout, Layout};

pub struct ChosenEncoding<E, const V: u8>(PhantomData<E>);

impl<E: Encode, const V: u8> ChosenEncoding<E, V> {
    pub const ENCODE: &'static EncKind = &EncKind::Option {
        ops: &OPTION,
        absent: Some(absent_unless::<E, V, false>),
        some: payload::<E>(V),
        some_ptr: payload_of::<E, V, false>,
    };
    pub const OPTIONAL_ENCODE: &'static EncKind = &EncKind::Option {
        ops: &OPTION,
        absent: Some(absent_unless::<E, V, true>),
        some: payload::<E>(V),
        some_ptr: payload_of::<E, V, true>,
    };
}

pub struct ChosenDecoding<'de, E, const V: u8>(PhantomData<fn(&'de ()) -> E>);

impl<'de, E: Decode<'de>, const V: u8> ChosenDecoding<'de, E, V> {
    pub const DECODE: &'static DecKind = &DecKind::Enum {
        ops: &CHOSEN,
        layout: &Layout {
            names: &[],
            fields: &[place(E::DECODE, V)],
        },
        drop: drop_fn::<E>(),
        variants: slice::from_ref(variant(E::DECODE, V)),
    };
    pub const OPTIONAL_DECODE: &'static DecKind = &DecKind::Option {
        ops: &CHOSEN,
        default: Some(none::<E>),
        drop: drop_fn::<Option<E>>(),
        some: Self::DECODE,
        assemble: some::<E>,
    };
}

const fn payload<E: Encode>(variant: u8) -> &'static EncKind {
    match E::ENCODE {
        EncKind::Enum { payloads, .. } => match payloads[variant as usize] {
            Some(payload) => payload,
            None => panic!("cbor-static: a flattened enum's variant holds a payload"),
        },
        _ => panic!("cbor-static: a flattened choice is an enum"),
    }
}

const fn place(kind: &'static DecKind, variant: u8) -> FieldLayout {
    match kind {
        DecKind::Enum { layout, .. } => layout.fields[variant as usize],
        _ => panic!("cbor-static: a flattened choice is an enum"),
    }
}

const fn variant(kind: &'static DecKind, variant: u8) -> &'static DecVariant {
    match kind {
        DecKind::Enum { variants, .. } => &variants[variant as usize],
        _ => panic!("cbor-static: a flattened choice is an enum"),
    }
}

/// The enum at `at`, or null for an `Option` of it that is `None`.
unsafe fn enum_at<E, const OPTIONAL: bool>(at: *const u8) -> *const u8 {
    if OPTIONAL {
        unsafe { some_ptr::<E>(at) }
    } else {
        at
    }
}

/// # Safety
/// `at` points to a valid `E`, or `Option<E>` when `OPTIONAL`.
unsafe fn absent_unless<E: Encode, const V: u8, const OPTIONAL: bool>(at: *const u8) -> bool {
    let EncKind::Enum { index, .. } = E::ENCODE else {
        return true;
    };
    let chosen = unsafe { enum_at::<E, OPTIONAL>(at) };
    chosen.is_null() || unsafe { index(chosen) } != V
}

/// Where variant `V`'s payload lives in the enum at `at`, which holds it.
///
/// # Safety
/// As [`absent_unless`], which is false.
unsafe fn payload_of<E: Encode, const V: u8, const OPTIONAL: bool>(at: *const u8) -> *const u8 {
    let EncKind::Enum {
        layout,
        payloads,
        field_ptr,
        ..
    } = E::ENCODE
    else {
        return ptr::null();
    };
    match payloads.get(usize::from(V)) {
        Some(Some(payload)) => payload_at(
            layout,
            *field_ptr,
            payload,
            unsafe { enum_at::<E, OPTIONAL>(at) },
            V,
        ),
        Some(None) | None => ptr::null(),
    }
}
