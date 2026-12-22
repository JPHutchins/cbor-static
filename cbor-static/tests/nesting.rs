#![forbid(unsafe_code)]
//! `Decode::NESTED_DECODERS`: raw views add one to their contents', containers and wrappers
//! decoded in the same pass forward it, derived types take the deepest field's, scalars count 0.

use cbor_static::{
    AnyTag, ArrayRef, Cbor, Chunks, Decode, Embedded, Int, MapRef, Nullable, RawCbor,
    SelfDescribed, Skipped, Tagged, TooDeep, Verbatim, Wrapped,
};

type View<'a> = ArrayRef<'a, u8>;

macro_rules! nests {
    ($($(#[$attr:meta])* $name:ident: $ty:ty => $count:expr;)*) => {$(
        $(#[$attr])*
        #[test]
        fn $name() {
            assert_eq!(<$ty as Decode<'static>>::NESTED_DECODERS, $count);
        }
    )*};
}

nests! {
    an_integer: u64 => 0;
    a_float: f64 => 0;
    a_bool: bool => 0;
    a_unit: () => 0;
    an_int: Int => 0;
    a_char: char => 0;
    a_borrowed_text: &'static str => 0;
    borrowed_bytes: &'static [u8] => 0;
    a_raw_item: RawCbor<'static> => 0;
    chunked_text: Chunks<'static, str> => 0;
    too_deep: TooDeep => 0;

    an_array_view: View<'static> => 1;
    an_array_view_of_array_views: ArrayRef<'static, View<'static>> => 2;
    a_map_view: MapRef<'static, u8, u8> => 1;
    a_map_view_of_array_view_values: MapRef<'static, u8, View<'static>> => 2;
    a_map_view_of_array_view_keys: MapRef<'static, View<'static>, u8> => 2;
    an_embedded_item: Embedded<u8> => 1;
    an_embedded_array_view: Embedded<View<'static>> => 2;
    a_wrapped_item: Wrapped<u8> => 1;
    a_wrapped_array_view: Wrapped<View<'static>> => 2;
    a_verbatim_item: Verbatim<'static, u8> => 1;
    a_verbatim_array_view: Verbatim<'static, View<'static>> => 2;
    a_wrapped_sequence: Wrapped<Group<'static>> => 2;

    an_option: Option<View<'static>> => 1;
    a_nullable: Nullable<View<'static>> => 1;
    a_tag: Tagged<1, View<'static>> => 1;
    a_self_described_item: SelfDescribed<View<'static>> => 1;
    any_tag: AnyTag<View<'static>> => 1;
    an_array: [View<'static>; 2] => 1;
    a_tuple_first: (View<'static>, u8) => 1;
    a_tuple_last: (u8, View<'static>) => 1;
    #[cfg(feature = "heapless")]
    a_bounded_vec: heapless::Vec<View<'static>, 2> => 1;
    #[cfg(feature = "heapless")]
    a_bounded_map: heapless::LinearMap<u8, View<'static>, 2> => 1;
    #[cfg(feature = "heapless")]
    a_bounded_map_keyed_by_a_nested_decoder: heapless::LinearMap<Embedded<u8>, u8, 2> => 1;
    #[cfg(feature = "heapless")]
    a_bounded_string: heapless::String<4> => 0;
    #[cfg(feature = "alloc")]
    a_vec: Vec<View<'static>> => 1;
    #[cfg(feature = "alloc")]
    a_box: Box<View<'static>> => 1;
    #[cfg(feature = "alloc")]
    a_btree_map: std::collections::BTreeMap<u8, View<'static>> => 1;
    #[cfg(feature = "alloc")]
    a_string: String => 0;
    #[cfg(feature = "alloc")]
    a_length_bounded_vec: cbor_static::Bounded<Vec<View<'static>>, 2> => 1;

    a_struct_takes_its_deepest_field: Fields<'static> => 2;
    a_field_not_decoded_as_its_type_counts_none: Uncounted<'static> => 0;
    #[cfg(feature = "alloc")]
    a_skipped_field_may_hold_its_own_type: Indexed => 0;
    a_newtype_struct_counts_its_field: Rows<'static> => 2;
    an_enum_takes_its_deepest_payload: Choice<'static> => 2;
    an_enum_takes_its_deepest_newtype_payload: Newtype<'static> => 2;
    a_flattened_field_counts: Flattening<'static> => 1;
    a_generic_struct_counts_its_parameter: Labelled<View<'static>> => 1;
    a_unit_struct: Unit => 0;
}

#[derive(Cbor)]
struct Fields<'a> {
    id: u8,
    rows: View<'a>,
    index: Option<MapRef<'a, u8, View<'a>>>,
}

#[derive(Cbor)]
struct Uncounted<'a> {
    id: u8,
    #[serde(skip)]
    skipped: Option<ArrayRef<'a, View<'a>>>,
    #[cbor(bytes)]
    key: [u8; 2],
    #[cbor(with = refused)]
    moduled: Wrapped<u8>,
    #[cbor(other)]
    unclaimed: Skipped,
}

/// A `with` module whose field type counts one nested decoder when decoded as itself.
mod refused {
    use cbor_static::{Error, TokenWriter, Tokens, Wrapped};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a module's `encode` takes the signature `with` gives it"
    )]
    pub fn encode(_: &Wrapped<u8>, writer: &mut TokenWriter<'_>) -> Result<(), Error> {
        use cbor_static::Token;

        writer.write(Token::Null).map(|_| ())
    }

    pub fn decode(_: &mut Tokens<'_>) -> Result<Wrapped<u8>, Error> {
        use cbor_static::ErrorKind;

        Err(ErrorKind::Unsupported.into())
    }
}

#[derive(Cbor)]
struct Rows<'a>(ArrayRef<'a, View<'a>>);

#[cfg(feature = "alloc")]
#[derive(Cbor)]
struct Indexed {
    id: u32,
    #[serde(skip)]
    index: std::collections::BTreeMap<u32, Self>,
}

#[derive(Cbor)]
enum Choice<'a> {
    Count(u8),
    Rows { rows: ArrayRef<'a, View<'a>> },
}

#[derive(Cbor)]
enum Newtype<'a> {
    Count(u8),
    Rows(ArrayRef<'a, View<'a>>),
}

#[derive(Cbor)]
struct Inner<'a> {
    rows: View<'a>,
}

#[derive(Cbor)]
struct Flattening<'a> {
    id: u8,
    #[serde(flatten)]
    inner: Inner<'a>,
}

#[derive(Cbor)]
#[cbor(sequence)]
struct Group<'a> {
    id: u8,
    rows: View<'a>,
}

#[derive(Cbor)]
struct Labelled<T> {
    inner: Option<T>,
}

#[derive(Cbor)]
struct Unit;
