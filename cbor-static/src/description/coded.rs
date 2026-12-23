//! How each form of field is coded: as its type is, or as one of the types here says.

use core::marker::PhantomData;

use super::structs::{counted, skips};
use super::{Coding, CodingOf, Decoded, Decoding, Direction, Encoding, Table};
use crate::engine::{
    ENCODE_SKIPPED, WithDecode, WithDecoding, WithEncode, WithEncoding, drop_fn, write_made,
};
use crate::lead::Lead;
use crate::schema::{
    ArrayForm, ByteString, Choice, DecKind, Decode, EncKind, Encode, Flat, MakeDefault, Order,
    Other,
};
use crate::stack::{Level, Unlevel};

#[diagnostic::on_unimplemented(
    message = "cbor-static: this field's type cannot be coded as its attributes say",
    label = "not coded as `{Self}`"
)]
pub trait Coded<D: Direction> {
    type Stack;
    const CODING: CodingOf<D>;
}

/// The heads a field's item can start with, as its container's leads hold them.
pub trait Starts<'de> {
    const LEAD: Lead;
}

/// `#[cbor(bytes)]`.
pub struct Bytes<T>(PhantomData<T>);
/// `#[cbor(with = module)]`, through the type that calls the module.
pub struct With<M>(PhantomData<M>);
/// A `skip`ped field, whose value `F` makes.
pub struct Skips<F>(PhantomData<F>);
/// The `MakeDefault` of a type's own `Default`.
pub struct Made<T>(PhantomData<T>);
/// An `other` field.
pub struct Captures<T: Other>(PhantomData<T>);
/// A flattened collection, the last field of a sequence.
pub struct Repeats<T>(PhantomData<T>);
/// A struct or keyed enum flattened into a map.
pub struct Flattens<T>(PhantomData<T>);
/// A struct flattened into an array.
pub struct Splices<T>(PhantomData<T>);
/// An `Option` whose presence the next item's head decides.
pub struct Counted<T>(PhantomData<T>);

impl<T: Default> MakeDefault for Made<T> {
    type Value = T;
    fn make() -> T {
        T::default()
    }
}

const fn encoded(kind: &'static EncKind, depth: usize, order: Order) -> CodingOf<Encoding> {
    Coding {
        kind,
        depth,
        facts: order,
        entries: None,
        counted: false,
        skips: false,
    }
}

const fn decoded(kind: &'static DecKind, depth: usize, facts: Decoded) -> Coding<DecKind, Decoded> {
    Coding {
        kind,
        depth,
        facts,
        entries: None,
        counted: false,
        skips: false,
    }
}

impl<T: Encode> Coded<Encoding> for T {
    type Stack = T::Stack;
    const CODING: CodingOf<Encoding> = encoded(T::ENCODE, T::MAX_DEPTH, T::ORDER);
}

impl<'de, T: Decode<'de>> Coded<Decoding<'de>> for T {
    type Stack = T::Stack;
    const CODING: CodingOf<Decoding<'de>> = decoded(
        T::DECODE,
        T::MAX_DEPTH,
        Decoded {
            contiguous: T::CONTIGUOUS,
            nested: T::NESTED_DECODERS,
            denies_unknown: T::DENIES_UNKNOWN,
        },
    );
}

impl<T: ByteString> Coded<Encoding> for Bytes<T> {
    type Stack = ();
    const CODING: CodingOf<Encoding> = encoded(T::ENCODE_BYTES, 0, Order::Any);
}

impl<'de, T: ByteString> Coded<Decoding<'de>> for Bytes<T> {
    type Stack = T::Stack;
    const CODING: CodingOf<Decoding<'de>> = decoded(T::DECODE_BYTES, T::MAX_DEPTH, Decoded::NONE);
}

impl<M: WithEncode> Coded<Encoding> for With<M> {
    type Stack = Level<()>;
    const CODING: CodingOf<Encoding> = encoded(WithEncoding::<M>::ENCODE, 1, Order::Conflict);
}

impl<'de, M: WithDecode<'de>> Coded<Decoding<'de>> for With<M> {
    type Stack = ();
    const CODING: CodingOf<Decoding<'de>> = decoded(
        WithDecoding::<'de, M>::DECODE,
        0,
        Decoded {
            contiguous: true,
            ..Decoded::NONE
        },
    );
}

impl<F: MakeDefault> Coded<Encoding> for Skips<F> {
    type Stack = ();
    const CODING: CodingOf<Encoding> = encoded(&ENCODE_SKIPPED, 0, Order::Any);
}

impl<'de, F: MakeDefault> Coded<Decoding<'de>> for Skips<F> {
    type Stack = ();
    const CODING: CodingOf<Decoding<'de>> = decoded(
        &DecKind::skipped(write_made::<F>, drop_fn::<F::Value>()),
        0,
        Decoded::NONE,
    );
}

impl<T: Other> Coded<Encoding> for Captures<T> {
    type Stack = T::Stack;
    const CODING: CodingOf<Encoding> = encoded(T::ENCODE_OTHER, T::MAX_DEPTH, T::ORDER);
}

impl<'de, T: Other> Coded<Decoding<'de>> for Captures<T> {
    type Stack = ();
    const CODING: CodingOf<Decoding<'de>> = decoded(
        T::DECODE_OTHER,
        0,
        Decoded {
            contiguous: T::CONTIGUOUS,
            ..Decoded::NONE
        },
    );
}

impl<T: Encode> Coded<Encoding> for Repeats<T> {
    type Stack = T::Stack;
    const CODING: CodingOf<Encoding> = encoded(T::SPLICED_ENCODE, T::MAX_DEPTH, T::ORDER);
}

impl<'de, T: Decode<'de>> Coded<Decoding<'de>> for Repeats<T> {
    type Stack = T::Stack;
    const CODING: CodingOf<Decoding<'de>> = Coding {
        kind: &DecKind::repeated(T::SPLICED_DECODE),
        ..<T as Coded<Decoding<'de>>>::CODING
    };
}

impl<T: Encode<Stack: Unlevel> + Flat<Encoding>> Coded<Encoding> for Flattens<T> {
    type Stack = <T::Stack as Unlevel>::Children;
    const CODING: CodingOf<Encoding> = Coding {
        depth: T::MAX_DEPTH - 1,
        entries: Some(Table {
            layout: Choice::layout(T::CHOICE, T::ENCODE.layout()),
            kinds: Choice::kinds(T::CHOICE, T::ENCODE.kinds()),
        }),
        ..<T as Coded<Encoding>>::CODING
    };
}

impl<'de, T: Decode<'de, Stack: Unlevel> + Flat<Decoding<'de>>> Coded<Decoding<'de>>
    for Flattens<T>
{
    type Stack = <T::Stack as Unlevel>::Children;
    const CODING: CodingOf<Decoding<'de>> = Coding {
        depth: T::MAX_DEPTH - 1,
        entries: Some(Table {
            layout: Choice::layout(T::CHOICE, T::DECODE.layout()),
            kinds: Choice::kinds(T::CHOICE, T::DECODE.kinds()),
        }),
        ..<T as Coded<Decoding<'de>>>::CODING
    };
}

impl<T: Encode<Stack: Unlevel> + ArrayForm<Encoding>> Coded<Encoding> for Splices<T> {
    type Stack = <T::Stack as Unlevel>::Children;
    const CODING: CodingOf<Encoding> = Coding {
        depth: T::MAX_DEPTH - 1,
        entries: Some(Table::of_struct(T::ENCODE.layout(), T::ENCODE.kinds())),
        counted: counted(T::FIELDS),
        skips: skips(T::FIELDS),
        ..<T as Coded<Encoding>>::CODING
    };
}

impl<'de, T: Decode<'de, Stack: Unlevel> + ArrayForm<Decoding<'de>>> Coded<Decoding<'de>>
    for Splices<T>
{
    type Stack = <T::Stack as Unlevel>::Children;
    const CODING: CodingOf<Decoding<'de>> = Coding {
        depth: T::MAX_DEPTH - 1,
        entries: Some(Table::of_struct(T::DECODE.layout(), T::DECODE.kinds())),
        counted: counted(T::FIELDS),
        skips: skips(T::FIELDS),
        ..<T as Coded<Decoding<'de>>>::CODING
    };
}

impl<'de, T: Decode<'de>> Starts<'de> for T {
    const LEAD: Lead = T::LEAD;
}

impl<T> Starts<'_> for Bytes<T> {
    const LEAD: Lead = Lead::BYTES;
}

impl<M> Starts<'_> for With<M> {
    const LEAD: Lead = Lead::ANY;
}

impl<F> Starts<'_> for Skips<F> {
    const LEAD: Lead = Lead::NONE;
}

impl<'de, T: Decode<'de>> Starts<'de> for Repeats<T> {
    const LEAD: Lead = T::SPLICED_LEAD;
}

impl<T> Starts<'_> for Splices<T> {
    const LEAD: Lead = Lead::ANY;
}

impl<'de, T: Decode<'de>> Starts<'de> for Counted<Option<T>> {
    const LEAD: Lead = T::LEAD;
}
