//! A unit, newtype or `transparent` struct: what it wraps, behind a check that it is laid out so.

use core::marker::PhantomData;

use super::message::require;
use super::{Coding, CodingOf, Decoding, Direction, Encoding, Field};
use crate::engine::{drop_fn, wraps};
use crate::schema::{DecKind, Order};

pub trait Wraps<D: Direction> {
    type Wrapped;
    const FIELD: Field<D::Kind, D::Facts>;
    const ORDER: Order = Order::Declared;
    /// [`encodes_wrapped`] or [`decodes_wrapped`], evaluated where the type is defined.
    const CHECKED: ();
}

/// Refuses a field that `T` cannot encode as.
///
/// # Panics
/// At compile time, naming it.
pub const fn encodes_wrapped<T: Wraps<Encoding>>() {
    let Field {
        name, at, coding, ..
    } = T::FIELD;
    laid_out::<T, T::Wrapped>(at);
    require!(
        T::ORDER.admits(coding.facts),
        "cbor-static: `",
        name,
        "` does not sort its map keys the same way"
    );
}

/// Refuses a field that `T` is not laid out as.
///
/// # Panics
/// At compile time.
pub const fn decodes_wrapped<'de, T: Wraps<Decoding<'de>>>() {
    laid_out::<T, T::Wrapped>(T::FIELD.at);
}

const fn laid_out<S, T>(at: usize) {
    assert!(
        wraps::<S, T>(at),
        "cbor-static: a unit or newtype struct must be laid out as what it wraps"
    );
}

/// As [`super::struct_encoding`], for a struct that is what it wraps.
#[must_use]
pub const fn wrap_encoding<T: Wraps<Encoding>>() -> CodingOf<Encoding> {
    WrapEncoding::<T>::CODING
}

/// As [`wrap_encoding`], to decode it.
#[must_use]
pub const fn wrap_decoding<'de, T: Wraps<Decoding<'de>>>() -> CodingOf<Decoding<'de>> {
    WrapDecoding::<'de, T>::CODING
}

struct WrapEncoding<T>(PhantomData<T>);

impl<T: Wraps<Encoding>> WrapEncoding<T> {
    const CODING: CodingOf<Encoding> = {
        let () = T::CHECKED;
        Coding {
            facts: match T::ORDER {
                order @ (Order::Bytewise | Order::LengthFirst) => order,
                Order::Any | Order::Declared | Order::Conflict => T::FIELD.coding.facts,
            },
            ..T::FIELD.coding
        }
    };
}

struct WrapDecoding<'de, T>(PhantomData<(&'de (), T)>);

impl<'de, T: Wraps<Decoding<'de>>> WrapDecoding<'de, T> {
    /// A decoded value drops as the wrapper, which may have its own `Drop`.
    const DROPPED: &'static DecKind = &T::FIELD.coding.kind.dropped_by(drop_fn::<T>());
    const CODING: CodingOf<Decoding<'de>> = {
        let () = T::CHECKED;
        Coding {
            kind: if core::mem::needs_drop::<T>() {
                Self::DROPPED
            } else {
                T::FIELD.coding.kind
            },
            ..T::FIELD.coding
        }
    };
}
