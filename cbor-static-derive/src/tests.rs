use proc_macro2::{TokenStream, TokenTree};
use syn::{DeriveInput, parse_quote};

fn leaves(tokens: TokenStream) -> Vec<TokenTree> {
    tokens
        .into_iter()
        .flat_map(|tree| match tree {
            TokenTree::Group(group) => leaves(group.stream()),
            leaf => vec![leaf],
        })
        .collect()
}

fn expanded(input: &DeriveInput) -> TokenStream {
    use crate::{Directions, codec};

    codec(input, Directions::Both).expect("a supported item")
}

fn after_unsafe(input: &DeriveInput) -> Vec<String> {
    leaves(expanded(input))
        .windows(2)
        .filter(|pair| matches!(&pair[0], TokenTree::Ident(ident) if ident == "unsafe"))
        .map(|pair| pair[1].to_string())
        .collect()
}

/// The descriptor const fns that assert (`field`, `names`) or size a blob (`names_len`).
const DESCRIPTOR_FNS: [&str; 3] = ["field", "names", "names_len"];

/// Every `__p::` call to one of [`DESCRIPTOR_FNS`], and whether an enclosing `const { }` block
/// holds it.
fn descriptor_calls(tokens: TokenStream, in_const: bool) -> Vec<(String, bool)> {
    use proc_macro2::Delimiter;

    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees
        .iter()
        .enumerate()
        .flat_map(|(at, tree)| {
            match tree {
            TokenTree::Group(group) => descriptor_calls(
                group.stream(),
                in_const
                    || (group.delimiter() == Delimiter::Brace
                        && at.checked_sub(1).and_then(|before| trees.get(before)).is_some_and(
                            |before| matches!(before, TokenTree::Ident(word) if word == "const"),
                        )),
            ),
            TokenTree::Ident(name)
                if DESCRIPTOR_FNS.contains(&name.to_string().as_str())
                    && at.checked_sub(3).and_then(|path| trees.get(path)).is_some_and(
                        |path| matches!(path, TokenTree::Ident(module) if module == "__p"),
                    ) =>
            {
                vec![(name.to_string(), in_const)]
            }
            _ => vec![],
        }
        })
        .collect()
}

fn inputs() -> Vec<DeriveInput> {
    structs().into_iter().chain(enums()).collect()
}

fn structs() -> Vec<DeriveInput> {
    vec![
        parse_quote!(
            struct Flat<'a> {
                a: u32,
                b: &'a str,
            }
        ),
        parse_quote!(
            struct Unit;
        ),
        parse_quote!(
            struct Name<'a>(&'a str);
        ),
        parse_quote!(
            struct Pair(u32, Option<u32>);
        ),
        parse_quote!(
            #[cbor(keys = Label, deny_unknown_fields)]
            struct Keyed {
                alg: i32,
            }
        ),
        parse_quote!(
            struct Mixed {
                #[cbor(key = -1)]
                a: u32,
                b: u32,
            }
        ),
        parse_quote!(
            #[cbor(array)]
            struct Positional {
                a: u32,
                b: Option<u32>,
            }
        ),
        parse_quote!(
            struct Generic<'a, T: Copy, const N: usize>
            where
                T: PartialEq,
            {
                a: [T; N],
                b: &'a str,
            }
        ),
        parse_quote!(
            struct Capturing<'a> {
                a: u32,
                #[cbor(other)]
                rest: Vec<RawEntry<'a>, 4>,
            }
        ),
        parse_quote!(
            #[cbor(deterministic)]
            struct Flattening<'a> {
                a: u32,
                #[serde(flatten)]
                inner: Inner<'a>,
            }
        ),
    ]
}

fn enums() -> Vec<DeriveInput> {
    vec![
        parse_quote!(
            enum Glue {
                A,
                B(u32),
                C { x: u32 },
            }
        ),
        parse_quote!(
            #[repr(u8)]
            enum Tag {
                A,
                B(u32),
                C { x: u32 },
            }
        ),
        parse_quote!(
            #[repr(C, u8)]
            enum GenericUnion<T> {
                A,
                B(T),
                C { x: T },
            }
        ),
        parse_quote!(
            #[repr(C, u8)]
            enum Union {
                A,
                B(u32),
                C { x: u32 },
            }
        ),
        parse_quote!(
            #[cbor(index)]
            enum Indexed {
                A,
                B(u32),
            }
        ),
        parse_quote!(
            enum Tagged {
                #[cbor(cbor_tag = 18)]
                A(u32),
                #[cbor(cbor_tag = 17)]
                B { x: u32 },
            }
        ),
        parse_quote!(
            #[serde(tag = "t")]
            enum Internal {
                A,
                B { x: u32 },
            }
        ),
        parse_quote!(
            #[serde(tag = "t", content = "c")]
            enum Adjacent {
                A,
                B(u32),
            }
        ),
        parse_quote!(
            #[serde(untagged)]
            enum Untagged {
                A,
                B(u32),
            }
        ),
    ]
}

#[test]
fn the_only_unsafe_in_derive_output_is_the_codec_trait_impls() {
    for input in inputs() {
        assert_eq!(after_unsafe(&input), ["impl", "impl"]);
    }
}

#[test]
fn every_descriptor_const_fn_call_is_in_an_inline_const_block() {
    let calls: Vec<(String, bool)> = inputs()
        .iter()
        .flat_map(|input| descriptor_calls(expanded(input), false))
        .collect();
    assert!(
        DESCRIPTOR_FNS
            .iter()
            .all(|name| calls.iter().any(|(call, _)| call == name)),
        "{calls:?}"
    );
    assert!(calls.iter().all(|&(_, in_const)| in_const), "{calls:?}");
}

/// The identifiers that only a field with `default`, `default = "path"` or `skip` brings into
/// derive output.
const FALLBACK_IDENTS: [&str; 6] = [
    "defaulted",
    "skipped",
    "ENCODE_SKIPPED",
    "write_default",
    "write_made",
    "MakeDefault",
];

fn fallback_idents(input: &DeriveInput) -> Vec<String> {
    leaves(expanded(input))
        .into_iter()
        .filter_map(|tree| match tree {
            TokenTree::Ident(ident) if FALLBACK_IDENTS.contains(&ident.to_string().as_str()) => {
                Some(ident.to_string())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_type_without_default_or_skip_emits_none_of_their_machinery() {
    for input in inputs() {
        assert_eq!(
            fallback_idents(&input),
            Vec::<String>::new(),
            "{ident}",
            ident = input.ident
        );
    }
    let fallbacks: [DeriveInput; 2] = [
        parse_quote!(
            struct Config {
                #[serde(default)]
                a: u32,
                #[serde(default = "five")]
                b: u32,
                #[serde(skip)]
                c: u32,
            }
        ),
        parse_quote!(
            enum Command {
                Move {
                    #[serde(default)]
                    a: u32,
                    #[serde(skip, default = "five")]
                    b: u32,
                },
            }
        ),
    ];
    for input in fallbacks {
        let found = fallback_idents(&input);
        assert!(
            FALLBACK_IDENTS
                .iter()
                .all(|ident| found.iter().any(|name| name == ident)),
            "{ident}: {found:?}",
            ident = input.ident
        );
    }
}

/// A type described without parsing any Rust, whose codec is the one that the derive writes for its
/// definition.
mod by_hand {
    use cbor_static_codegen::{Field, Item, Key, Mode, Payload, Shape, StructForm, Variant};
    use proc_macro2::Span;
    use quote::format_ident;
    use syn::{DeriveInput, Generics, Ident, Member, Type, parse_quote};

    fn assert_derived(item: Item, definition: &DeriveInput) {
        use cbor_static_codegen::{Directions, check, emit};

        use super::expanded;

        assert_eq!(
            emit(&check(item).expect("a type with a codec"), Directions::Both).to_string(),
            expanded(definition).to_string()
        );
    }

    fn named(name: &str) -> Member {
        Member::Named(format_ident!("{name}"))
    }

    fn text(name: &str, ty: Type) -> Field {
        Field::plain(
            named(name),
            Span::call_site(),
            ty,
            Key::Text(name.to_owned()),
        )
    }

    fn variant(ident: Ident, name: &str, payload: Payload) -> Variant {
        Variant {
            ident,
            span: Span::call_site(),
            name: name.to_owned(),
            cbor_tag: None,
            discriminant: None,
            payload,
        }
    }

    #[test]
    fn a_struct() {
        use cbor_static_codegen::{Bound, Len, Unknown};

        assert_derived(
            Item {
                ident: format_ident!("Reading"),
                generics: parse_quote!(<'a>),
                shape: Shape::Struct {
                    fields: vec![
                        Field::plain(
                            named("cached"),
                            Span::call_site(),
                            parse_quote!(u8),
                            Key::Skipped,
                        ),
                        text("id", parse_quote!(u32)),
                        Field {
                            skip_if_none: true,
                            ..text("note", parse_quote!(Option<&'a str>))
                        },
                        Field {
                            bound: Some(Bound::Len(Len::AtMost(parse_quote!(4)))),
                            bytes: true,
                            ..text("raw", parse_quote!(Vec<u8, 8>))
                        },
                    ]
                    .into(),
                    form: StructForm::Map {
                        unknown: Unknown::Deny,
                    },
                    order: Mode::Bytewise,
                    labels: None,
                },
                max_encoded_len: false,
                streaming: false,
            },
            &parse_quote!(
                #[cbor(deterministic)]
                #[serde(deny_unknown_fields)]
                struct Reading<'a> {
                    #[serde(skip)]
                    cached: u8,
                    id: u32,
                    #[serde(skip_serializing_if = "Option::is_none")]
                    note: Option<&'a str>,
                    #[cbor(bytes, max_len = 4)]
                    raw: Vec<u8, 8>,
                }
            ),
        );
    }

    #[test]
    fn an_array_struct_with_options() {
        let field =
            |name: &str, ty: Type| Field::plain(named(name), Span::call_site(), ty, Key::Position);
        assert_derived(
            Item {
                ident: format_ident!("Row"),
                generics: Generics::default(),
                shape: Shape::Struct {
                    fields: vec![
                        field("id", parse_quote!(u32)),
                        field("level", parse_quote!(Option<i8>)),
                    ]
                    .into(),
                    form: StructForm::Array,
                    order: Mode::Declared,
                    labels: None,
                },
                max_encoded_len: true,
                streaming: false,
            },
            &parse_quote!(
                #[cbor(array, max_encoded_len)]
                struct Row {
                    id: u32,
                    level: Option<i8>,
                }
            ),
        );
    }

    #[test]
    fn an_enum() {
        use cbor_static_codegen::{EnumForm, Offsets, Repr};
        use syn::Index;

        let place = |at: usize, ty: Type| {
            Field::plain(
                Member::Unnamed(Index::from(at)),
                Span::call_site(),
                ty,
                Key::Position,
            )
        };
        assert_derived(
            Item {
                ident: format_ident!("Command"),
                generics: Generics::default(),
                shape: Shape::Enum {
                    variants: vec![
                        variant(format_ident!("Idle"), "Idle", Payload::Unit),
                        variant(
                            format_ident!("Set"),
                            "Set",
                            Payload::Newtype(Box::new(place(0, parse_quote!(u32)))),
                        ),
                        variant(
                            format_ident!("Move"),
                            "Move",
                            Payload::Struct(
                                vec![text("x", parse_quote!(i32)), text("y", parse_quote!(i32))]
                                    .into(),
                            ),
                        ),
                        variant(
                            format_ident!("Pair"),
                            "Pair",
                            Payload::Positional(
                                vec![place(0, parse_quote!(u8)), place(1, parse_quote!(u8))].into(),
                            ),
                        ),
                    ],
                    repr: Repr::U8,
                    form: EnumForm::External,
                    offsets: Offsets::Shadows,
                    order: Mode::Declared,
                },
                max_encoded_len: false,
                streaming: false,
            },
            &parse_quote!(
                #[repr(u8)]
                enum Command {
                    Idle,
                    Set(u32),
                    Move { x: i32, y: i32 },
                    Pair(u8, u8),
                }
            ),
        );
    }
}
