//! What `check` refuses in a type described by hand, a case for each reason.

use cbor_static_codegen::{
    Bound, EnumForm, Field, Item, Key, Mode, Offsets, Payload, Repr, Shape, StructForm, Unknown,
    Variant,
};
use proc_macro2::Span;
use quote::format_ident;
use rstest::rstest;
use syn::{ExprRange, Member, Path, RangeLimits, Type, parse_quote};

const MAP: StructForm = StructForm::Map {
    unknown: Unknown::Skip,
};
const DENYING: StructForm = StructForm::Map {
    unknown: Unknown::Deny,
};

fn item(shape: Shape) -> Item {
    use syn::Generics;

    Item {
        ident: format_ident!("Described"),
        generics: Generics::default(),
        shape,
        max_encoded_len: false,
        streaming: false,
    }
}

fn structure(form: StructForm, fields: impl IntoIterator<Item = Field>) -> Item {
    keyed_by(None, form, fields)
}

fn keyed_by(
    labels: Option<Path>,
    form: StructForm,
    fields: impl IntoIterator<Item = Field>,
) -> Item {
    item(Shape::Struct {
        fields: fields.into_iter().collect::<Vec<_>>().into(),
        form,
        order: Mode::Declared,
        labels,
    })
}

fn newtype(field: Field) -> Item {
    item(Shape::Newtype {
        field: Box::new(field),
        order: Mode::Declared,
    })
}

fn choice(form: EnumForm, variants: impl IntoIterator<Item = Variant>) -> Item {
    laid_out(
        form,
        Repr::Rust,
        (Offsets::Shadows, Mode::Declared),
        variants,
    )
}

fn laid_out(
    form: EnumForm,
    repr: Repr,
    (offsets, order): (Offsets, Mode),
    variants: impl IntoIterator<Item = Variant>,
) -> Item {
    item(Shape::Enum {
        variants: variants.into_iter().collect(),
        repr,
        form,
        offsets,
        order,
    })
}

fn internal() -> EnumForm {
    EnumForm::Internal {
        tag: "type".to_owned(),
    }
}

fn adjacent(tag: &str, content: &str) -> EnumForm {
    EnumForm::Adjacent {
        tag: tag.to_owned(),
        content: content.to_owned(),
    }
}

/// A required `u32` called `name`.
fn field(name: &str, key: Key) -> Field {
    Field::plain(
        Member::Named(format_ident!("{name}")),
        Span::call_site(),
        parse_quote!(u32),
        key,
    )
}

fn text(name: &str) -> Field {
    field(name, Key::Text(name.to_owned()))
}

fn typed(ty: Type, field: Field) -> Field {
    Field { ty, ..field }
}

fn label(name: &str) -> Field {
    field(
        name,
        Key::Label(format_ident!("{variant}", variant = name.to_uppercase())),
    )
}

fn place(at: usize) -> Field {
    use syn::Index;

    Field {
        member: Member::Unnamed(Index::from(at)),
        ..field("unused", Key::Position)
    }
}

fn bytes(field: Field) -> Field {
    Field {
        bytes: true,
        ..field
    }
}

fn defaulted(field: Field) -> Field {
    use cbor_static_codegen::Fallback;

    Field {
        default: Fallback::Default,
        ..field
    }
}

fn with(field: Field) -> Field {
    Field {
        with_module: Some(parse_quote!(module)),
        ..field
    }
}

fn ranged(field: Field) -> Field {
    Field {
        bound: Some(Bound::Range(parse_quote!(1..=5))),
        ..field
    }
}

fn at_least_one(field: Field) -> Field {
    use cbor_static_codegen::Len;

    Field {
        bound: Some(Bound::Len(Len::AtLeast(parse_quote!(1)))),
        ..field
    }
}

fn variant(name: &str, payload: Payload) -> Variant {
    Variant {
        ident: format_ident!("{name}"),
        span: Span::call_site(),
        name: name.to_owned(),
        cbor_tag: None,
        discriminant: None,
        payload,
    }
}

fn unit(name: &str) -> Variant {
    variant(name, Payload::Unit)
}

fn wrapping(name: &str, field: Field) -> Variant {
    variant(name, Payload::Newtype(Box::new(field)))
}

fn tagged(tag: u64, variant: Variant) -> Variant {
    Variant {
        cbor_tag: Some(tag),
        ..variant
    }
}

fn many<T>(count: usize, each: impl Fn(&str) -> T) -> Vec<T> {
    (0..count).map(|at| each(&format!("X{at}"))).collect()
}

#[rstest]
#[case::more_than_64_fields(structure(MAP, many(65, text)), "at most 64 fields")]
#[case::key_shared(
    structure(MAP, [text("a"), field("b", Key::Text("a".to_owned()))]),
    "fields `a` and `b` share the key \"a\""
)]
#[case::key_over_255_bytes(
    structure(MAP, [field("a", Key::Text("n".repeat(256)))]),
    "names are at most 255 bytes"
)]
#[case::key_in_an_array(
    structure(StructForm::Array, [text("a")]),
    "`array` and `sequence` fields are positional"
)]
#[case::position_in_a_map(
    structure(MAP, [field("a", Key::Position)]),
    "a map's field has a key, not a position"
)]
#[case::label_of_no_enum(
    structure(MAP, [label("a")]),
    "one enum's variants label every key"
)]
#[case::label_beside_another_key(
    keyed_by(Some(parse_quote!(Label)), MAP, [field("a", Key::Int(1)), label("b")]),
    "one enum's variants label every key"
)]
#[case::omitted_without_an_option(
    structure(MAP, [Field { skip_if_none: true, ..text("a") }]),
    "`skip_serializing_if` needs an `Option` field"
)]
#[case::skipped_in_a_sequence(
    structure(StructForm::Sequence, [field("a", Key::Skipped)]),
    "it takes no `skip`ped field"
)]
#[case::skipped_with_bytes(
    structure(MAP, [bytes(field("a", Key::Skipped))]),
    "a skipped field takes only `default`"
)]
#[case::skipped_with_a_bound(
    structure(MAP, [ranged(field("a", Key::Skipped))]),
    "a skipped field takes only `default`"
)]
#[case::other_in_an_array(
    structure(StructForm::Array, [field("a", Key::Other)]),
    "`other` takes a map's unknown entries"
)]
#[case::other_with_bytes(
    structure(MAP, [bytes(field("a", Key::Other))]),
    "an `other` field takes no other field attribute but `max_len`"
)]
#[case::other_with_a_least_length(
    structure(MAP, [at_least_one(field("a", Key::Other))]),
    "an `other` field takes no other field attribute but `max_len`"
)]
#[case::other_where_unknown_keys_are_denied(
    structure(DENYING, [field("a", Key::Other)]),
    "the unknown entries `deny_unknown_fields` rejects"
)]
#[case::other_twice(
    structure(MAP, [field("a", Key::Other), field("b", Key::Other)]),
    "a struct takes one `other` field"
)]
#[case::flattened_with_a_default(
    structure(MAP, [defaulted(field("a", Key::Flattened))]),
    "a `flatten` field takes no other field attribute"
)]
#[case::flattened_parameter(
    Item {
        generics: parse_quote!(<T>),
        ..structure(MAP, [typed(parse_quote!(Option<T>), field("a", Key::Flattened))])
    },
    "a type parameter cannot be flattened yet"
)]
#[case::flattened_vec_in_a_map(
    structure(MAP, [typed(parse_quote!(Vec<Row>), field("a", Key::Flattened))]),
    "a flattened `Vec` is a `sequence` struct's last field"
)]
#[case::flattened_vec_not_repeated_in_a_sequence(
    structure(
        StructForm::Sequence,
        [typed(parse_quote!(Vec<Row>), field("a", Key::Flattened))]
    ),
    "a flattened `Vec` is a `sequence` struct's last field"
)]
#[case::repeated_in_an_array(
    structure(StructForm::Array, [field("a", Key::Repeated)]),
    "a flattened `Vec` is a `sequence` struct's last field"
)]
#[case::repeated_before_the_last(
    structure(
        StructForm::Sequence,
        [field("a", Key::Repeated), field("b", Key::Position)]
    ),
    "a flattened `Vec` is a `sequence` struct's last field"
)]
#[case::with_and_bytes(
    structure(MAP, [with(bytes(text("a")))]),
    "a `with` field's module writes it"
)]
#[case::range_of_bytes(
    structure(MAP, [ranged(bytes(text("a")))]),
    "check a field as its own type writes it, so they take no `bytes`"
)]
#[case::range_without_an_end(
    structure(
        MAP,
        [Field { bound: Some(Bound::Range(parse_quote!(..))), ..text("a") }]
    ),
    "`range` takes a range"
)]
#[case::inclusive_range_without_an_end(
    structure(
        MAP,
        [Field {
            bound: Some(Bound::Range(ExprRange {
                limits: RangeLimits::Closed(<syn::Token![..=]>::default()),
                ..parse_quote!(1..)
            })),
            ..text("a")
        }]
    ),
    "`range` takes a range"
)]
#[case::range_with_a_default(
    structure(MAP, [ranged(defaulted(text("a")))]),
    "so they take no `default`"
)]
#[case::least_length_with_a_default(
    structure(MAP, [at_least_one(defaulted(text("a")))]),
    "so it takes no `default`"
)]
#[case::tuple_field_with_a_default(
    structure(StructForm::Array, [place(0), defaulted(place(1))]),
    "a positional field takes only"
)]
#[case::newtype_with_a_key(newtype(text("a")), "a positional field takes only")]
#[case::holding_itself(
    structure(MAP, [typed(parse_quote!(Option<Described>), text("a"))]),
    "`Described` holds itself"
)]
#[case::two_lifetimes(
    Item { generics: parse_quote!(<'a, 'b>), ..item(Shape::Unit) },
    "at most one unbounded lifetime parameter"
)]
#[case::bounded_lifetime(
    Item { generics: parse_quote!(<'a: 'static>), ..item(Shape::Unit) },
    "at most one unbounded lifetime parameter"
)]
fn refuses_a_struct(#[case] item: Item, #[case] reason: &str) {
    assert_refused(item, reason);
}

#[rstest]
#[case::no_variants(choice(EnumForm::External, []), "an enum needs a variant")]
#[case::more_than_64_variants(choice(EnumForm::External, many(65, unit)), "at most 64 variants")]
#[case::name_shared(
    choice(
        EnumForm::External,
        [unit("A"), Variant { name: "A".to_owned(), ..unit("B") }]
    ),
    "variants `A` and `B` share the name \"A\""
)]
#[case::name_over_255_bytes(
    choice(EnumForm::External, [Variant { name: "n".repeat(256), ..unit("A") }]),
    "names are at most 255 bytes"
)]
#[case::tag_over_255_bytes(
    choice(EnumForm::Internal { tag: "n".repeat(256) }, [unit("A")]),
    "names are at most 255 bytes"
)]
#[case::content_over_255_bytes(
    choice(adjacent("t", &"n".repeat(256)), [unit("A")]),
    "names are at most 255 bytes"
)]
#[case::tag_that_is_the_content(
    choice(adjacent("t", "t"), [unit("A")]),
    "`tag` and `content` must differ"
)]
#[case::tag_that_is_a_key(
    choice(internal(), [variant("A", Payload::Struct(vec![text("type")].into()))]),
    "this field's key is the enum's tag, `type`"
)]
#[case::tag_in_a_positional_variant(
    choice(internal(), [variant("A", Payload::Positional(vec![place(0), place(1)].into()))]),
    "its variants are not positional"
)]
#[case::tag_in_a_map_that_a_module_writes(
    choice(internal(), [wrapping("A", with(place(0)))]),
    "so no `with` module may write it"
)]
#[case::tag_among_sorted_keys(
    laid_out(internal(), Repr::Rust, (Offsets::Shadows, Mode::Bytewise), [unit("A")]),
    "takes no key order"
)]
#[case::cbor_tag_on_some_variants(
    choice(
        EnumForm::CborTag,
        [tagged(1, wrapping("A", place(0))), wrapping("B", place(0))]
    ),
    "`cbor_tag` goes on every variant or on none"
)]
#[case::cbor_tag_in_another_form(
    choice(EnumForm::Index, [tagged(1, wrapping("A", place(0)))]),
    "tells apart a `cbor_tag` enum's variants alone"
)]
#[case::cbor_tag_shared(
    choice(
        EnumForm::CborTag,
        [tagged(1, wrapping("A", place(0))), tagged(1, wrapping("B", place(0)))]
    ),
    "variants `A` and `B` share a `cbor_tag`"
)]
#[case::cbor_tag_of_nothing(
    choice(EnumForm::CborTag, [tagged(1, unit("A"))]),
    "a `cbor_tag` variant needs a payload"
)]
#[case::own_offsets_without_a_repr(
    laid_out(EnumForm::External, Repr::Rust, (Offsets::Enum, Mode::Declared), [unit("A")]),
    "`offset_of_enum` needs repr(u8)"
)]
#[case::own_offsets_with_a_discriminant(
    laid_out(
        EnumForm::External,
        Repr::U8,
        (Offsets::Enum, Mode::Declared),
        [Variant { discriminant: Some(parse_quote!(3)), ..unit("A") }]
    ),
    "`offset_of_enum` needs repr(u8)"
)]
#[case::position_in_a_struct_variant(
    choice(
        EnumForm::External,
        [variant("A", Payload::Struct(vec![field("a", Key::Position)].into()))]
    ),
    "a map's field has a key, not a position"
)]
#[case::key_in_a_positional_variant(
    choice(EnumForm::External, [variant("A", Payload::Positional(vec![text("a")].into()))]),
    "`array` and `sequence` fields are positional"
)]
#[case::flattened_in_a_variant(
    choice(
        EnumForm::External,
        [variant("A", Payload::Struct(vec![field("a", Key::Flattened)].into()))]
    ),
    "`flatten` and `other` go on a struct's fields, not a variant's"
)]
#[case::other_in_a_variant(
    choice(
        EnumForm::External,
        [variant("A", Payload::Struct(vec![field("a", Key::Other)].into()))]
    ),
    "`flatten` and `other` go on a struct's fields, not a variant's"
)]
#[case::flattened_in_a_positional_variant(
    choice(
        EnumForm::External,
        [variant("A", Payload::Positional(vec![field("a", Key::Flattened)].into()))]
    ),
    "a positional variant's fields are not flattened"
)]
#[case::newtype_variant_with_a_default(
    choice(EnumForm::External, [wrapping("A", defaulted(place(0)))]),
    "a positional field takes only"
)]
fn refuses_an_enum(#[case] item: Item, #[case] reason: &str) {
    assert_refused(item, reason);
}

fn assert_refused(item: Item, reason: &str) {
    use cbor_static_codegen::check;

    let refusal = check(item).err().expect("a type without a codec");
    assert!(refusal.to_string().contains(reason), "{refusal}");
}
