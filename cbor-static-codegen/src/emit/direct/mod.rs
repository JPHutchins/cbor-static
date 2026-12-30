//! The direct path's hooks: straight-line reads and writes for the shapes it covers, in force
//! only when every field's type is covered too, which each type's own const says.

mod keyed;

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use super::Trait;
use crate::model::{Fallback, Field, Item, Key, Payload, Variant};
use keyed::{Keyed, keyed};

/// What the direct path reads and writes for an item.
enum Covered<'a> {
    /// An `array` struct or tuple struct.
    Array(Positional<'a>),
    /// A map struct keyed by integers.
    Map(Keyed<'a>),
    /// A newtype struct: its field.
    Newtype(&'a Field),
    /// A unit struct: null.
    Unit,
    /// An `index` enum, each variant at its position.
    Index(Vec<(usize, &'a Variant, Arm<'a>)>),
}

/// An index enum variant's payload.
enum Arm<'a> {
    Unit,
    Newtype(&'a Field),
    Positional(Positional<'a>),
    Keyed(Keyed<'a>),
}

/// Fields read and written as consecutive elements: the kept ones in order, the skipped ones
/// defaulted.
struct Positional<'a> {
    kept: Vec<&'a Field>,
    skipped: Vec<&'a Field>,
}

fn covered(item: &Item) -> Option<Covered<'_>> {
    use crate::model::{EnumForm, Mode, Shape, StructForm, Unknown};

    match &item.shape {
        Shape::Struct {
            fields,
            form: StructForm::Array,
            order: Mode::Declared,
            ..
        } => positional(fields).map(Covered::Array),
        Shape::Struct {
            fields,
            form: StructForm::Map { unknown },
            order: Mode::Declared,
            ..
        } => keyed(fields, *unknown == Unknown::Deny).map(Covered::Map),
        Shape::Newtype {
            field,
            order: Mode::Declared,
        } if plain(field) => Some(Covered::Newtype(field)),
        Shape::Unit => Some(Covered::Unit),
        Shape::Enum {
            variants,
            form: EnumForm::Index,
            order: Mode::Declared,
            ..
        } => variants
            .iter()
            .enumerate()
            .map(|(index, variant)| Some((index, variant, arm(&variant.payload)?)))
            .collect::<Option<_>>()
            .map(Covered::Index),
        Shape::Struct { .. } | Shape::Newtype { .. } | Shape::Enum { .. } => None,
    }
}

fn arm(payload: &Payload) -> Option<Arm<'_>> {
    match payload {
        Payload::Unit => Some(Arm::Unit),
        Payload::Newtype(field) if plain(field) => Some(Arm::Newtype(field)),
        Payload::Positional(fields) => positional(fields).map(Arm::Positional),
        Payload::Struct(fields) => keyed(fields, false).map(Arm::Keyed),
        Payload::Newtype(_) => None,
    }
}

fn positional(fields: &[Field]) -> Option<Positional<'_>> {
    fields.iter().all(plain).then(|| {
        let (kept, skipped) = fields
            .iter()
            .partition(|field| matches!(field.key, Key::Position));
        Positional { kept, skipped }
    })
}

/// A field coded by its type alone: no `bytes`, bound, `with` or `skip_serializing_if`.
fn plain(field: &Field) -> bool {
    matches!(field.key, Key::Position | Key::Skipped) && !field.counted() && coded_alone(field)
}

fn coded_alone(field: &Field) -> bool {
    !field.bytes && field.bound.is_none() && field.with_module.is_none()
}

/// The hooks `which` impl overrides for `item`, or none when the direct path does not cover it
/// or the item is `streaming`.
pub fn hooks(item: &Item, which: Trait) -> TokenStream {
    covered(item)
        .filter(|_| !item.streaming)
        .map_or_else(TokenStream::new, |covered| match which {
            Trait::Encode => encode(&covered),
            Trait::Decode => decode(&covered),
        })
}

impl Covered<'_> {
    /// The type of every field read or written.
    fn types(&self) -> Vec<&syn::Type> {
        match self {
            Self::Array(fields) => fields.kept.iter().map(|field| &field.ty).collect(),
            Self::Map(fields) => fields.types(),
            Self::Newtype(field) => vec![&field.ty],
            Self::Unit => Vec::new(),
            Self::Index(variants) => variants
                .iter()
                .flat_map(|(_, _, arm)| match arm {
                    Arm::Unit => Vec::new(),
                    Arm::Newtype(field) => vec![&field.ty],
                    Arm::Positional(fields) => fields.kept.iter().map(|field| &field.ty).collect(),
                    Arm::Keyed(fields) => fields.types(),
                })
                .collect(),
        }
    }
}

fn decode(covered: &Covered) -> TokenStream {
    let tys = covered.types();
    let (body, absent) = match covered {
        Covered::Array(fields) => {
            let read = fields.read(&quote!(Self), &format_ident!("__items"));
            (
                quote! {
                    let mut __items = __reader.array()?;
                    #read
                    ::core::result::Result::Ok(__value)
                },
                TokenStream::new(),
            )
        }
        Covered::Map(fields) => (
            fields.read(
                &quote!(Self),
                &quote!(const { <Self as ::cbor_static::Decode<'__de>>::DECODE.layout() }),
            ),
            TokenStream::new(),
        ),
        Covered::Newtype(Field { member, ty, .. }) => (
            quote! {
                <#ty as ::cbor_static::Decode<'__de>>::direct_read(__reader).map(|__value| Self { #member: __value })
            },
            quote! {
                fn direct_absent() -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
                    <#ty as ::cbor_static::Decode<'__de>>::direct_absent().map(|__value| Self { #member: __value })
                }
            },
        ),
        Covered::Unit => (
            quote!(<() as ::cbor_static::Decode<'__de>>::direct_read(__reader).map(|()| Self)),
            TokenStream::new(),
        ),
        Covered::Index(variants) => {
            let payloads = variants.iter().map(|(_, _, arm)| !matches!(arm, Arm::Unit));
            let arms = variants.iter().map(|(index, Variant { ident, .. }, arm)| {
                let index = u8::try_from(*index).unwrap_or(u8::MAX);
                match arm {
                    Arm::Unit => quote! {
                        __p::direct::Variant::Unit(#index) => ::core::result::Result::Ok(Self::#ident),
                    },
                    Arm::Newtype(Field { member, ty, .. }) => quote! {
                        __p::direct::Variant::Payload(#index, mut __items) => {
                            let __value = Self::#ident {
                                #member: (&mut __items).payload(__reader, <#ty as ::cbor_static::Decode<'__de>>::direct_read)?,
                            };
                            __items.finish(__reader)?;
                            ::core::result::Result::Ok(__value)
                        }
                    },
                    Arm::Keyed(fields) => {
                        let read = fields.read(
                            &quote!(Self::#ident),
                            &quote!(const { <Self as ::cbor_static::Decode<'__de>>::DECODE.payload_layout(#index as ::core::primitive::usize) }),
                        );
                        quote! {
                            __p::direct::Variant::Payload(#index, mut __items) => {
                                let __value = (&mut __items).payload(__reader, |__reader| { #read })?;
                                __items.finish(__reader)?;
                                ::core::result::Result::Ok(__value)
                            }
                        }
                    }
                    Arm::Positional(fields) => {
                        let read = fields.read(&quote!(Self::#ident), &format_ident!("__fields"));
                        quote! {
                            __p::direct::Variant::Payload(#index, mut __items) => {
                                let mut __fields = (&mut __items).fields(__reader);
                                #read
                                __items.finish(__reader)?;
                                ::core::result::Result::Ok(__value)
                            }
                        }
                    }
                }
            });
            (
                quote! {
                    match __reader.variant(const { <Self as ::cbor_static::Decode<'__de>>::DECODE.layout() }, &[#(#payloads),*])? {
                        #(#arms)*
                        _ => ::core::result::Result::Err(::cbor_static::ErrorKind::Unsupported),
                    }
                },
                TokenStream::new(),
            )
        }
    };
    quote! {
        const DIRECT_DECODE: ::core::primitive::bool = true #(&& <#tys as ::cbor_static::Decode<'__de>>::DIRECT_DECODE)*;
        fn direct_read(__reader: &mut __p::direct::Reader<'__de>) -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
            #body
        }
        #absent
    }
}

fn encode(covered: &Covered) -> TokenStream {
    let tys = covered.types();
    let (body, absent) = match covered {
        Covered::Array(fields) => (
            fields.write(
                &fields
                    .kept
                    .iter()
                    .map(|Field { member, .. }| quote!(&self.#member))
                    .collect::<Vec<_>>(),
                &quote!(__writer.array(__len)?;),
            ),
            TokenStream::new(),
        ),
        Covered::Map(fields) => (
            fields.write(
                &fields
                    .kept()
                    .map(|(_, Field { member, .. })| quote!(&self.#member))
                    .collect::<Vec<_>>(),
                &quote!(const { <Self as ::cbor_static::Encode>::ENCODE.layout() }),
            ),
            TokenStream::new(),
        ),
        Covered::Newtype(Field { member, .. }) => (
            quote!(::cbor_static::Encode::direct_write(&self.#member, __writer)),
            quote! {
                fn direct_absent(&self) -> ::core::primitive::bool {
                    ::cbor_static::Encode::direct_absent(&self.#member)
                }
            },
        ),
        Covered::Unit => (
            quote!(::cbor_static::Encode::direct_write(&(), __writer)),
            TokenStream::new(),
        ),
        Covered::Index(variants) => {
            let arms = variants.iter().map(|(index, Variant { ident, .. }, arm)| {
                let index = u8::try_from(*index).unwrap_or(u8::MAX);
                let head = |len| quote!(__writer.variant_array(const { <Self as ::cbor_static::Encode>::ENCODE.layout() }, #index, #len)?;);
                let head_two = head(quote!(2));
                match arm {
                    Arm::Unit => quote! {
                        Self::#ident => __writer.variant(const { <Self as ::cbor_static::Encode>::ENCODE.layout() }, #index),
                    },
                    Arm::Newtype(Field { member, .. }) => quote! {
                        Self::#ident { #member: __value } => {
                            #head_two
                            ::cbor_static::Encode::direct_write(__value, __writer)
                        }
                    },
                    Arm::Keyed(fields) => {
                        let members: Vec<_> = fields.kept().map(|(_, field)| &field.member).collect();
                        let bindings = bindings(members.len());
                        let write = fields.write(
                            &bindings,
                            &quote!(const { <Self as ::cbor_static::Encode>::ENCODE.payload_layout(#index as ::core::primitive::usize) }),
                        );
                        quote! {
                            Self::#ident { #(#members: #bindings,)* .. } => {
                                #head_two
                                #write
                            }
                        }
                    }
                    Arm::Positional(fields) => {
                        let members = fields.kept.iter().map(|field| &field.member);
                        let bindings = bindings(fields.kept.len());
                        let write = fields.write(&bindings, &head(quote!(1 + __len)));
                        quote! {
                            Self::#ident { #(#members: #bindings,)* .. } => { #write }
                        }
                    }
                }
            });
            (quote!(match self { #(#arms)* }), TokenStream::new())
        }
    };
    quote! {
        const DIRECT_ENCODE: ::core::primitive::bool = true #(&& <#tys as ::cbor_static::Encode>::DIRECT_ENCODE)*;
        fn direct_write(&self, __writer: &mut __p::direct::Writer<'_>) -> ::core::result::Result<(), ::cbor_static::ErrorKind> {
            #body
        }
        #absent
    }
}

impl Positional<'_> {
    /// Reads the fields from `items` into `__value`, built by `ctor`, and ends `items`.
    fn read(&self, ctor: &TokenStream, items: &Ident) -> TokenStream {
        let reads = self.kept.iter().map(|field| {
            let Field { member, ty, .. } = field;
            let absent = absent(field);
            quote!(#member: (&mut #items).field(__reader, <#ty as ::cbor_static::Decode<'__de>>::direct_read, #absent)?)
        });
        let defaults = self.skipped.iter().map(|field| {
            let member = &field.member;
            let value = skipped(field);
            quote!(#member: #value)
        });
        let finish = if self.skipped.is_empty() {
            quote!(finish)
        } else {
            quote!(finish_before_skipped)
        };
        quote! {
            let __value = #ctor { #(#reads,)* #(#defaults,)* };
            #items.#finish(__reader)?;
        }
    }

    /// Writes `head`, which names the count of fields as `__len`, then the kept fields, each
    /// reached by its expression in `values`, up to the last present trailing `Option`.
    fn write(&self, values: &[TokenStream], head: &TokenStream) -> TokenStream {
        let fixed = self
            .kept
            .iter()
            .rposition(|field| !field.omitted_by_place(false))
            .map_or(0, |last| last + 1);
        let lengths = values
            .iter()
            .enumerate()
            .skip(fixed)
            .rev()
            .map(|(index, value)| {
                let len = index + 1;
                quote!(if !::cbor_static::Encode::direct_absent(#value) { #len } else)
            });
        let writes = values.iter().enumerate().map(|(index, value)| {
            let write = quote!(::cbor_static::Encode::direct_write(#value, __writer)?;);
            if index < fixed {
                write
            } else {
                quote!(if __len > #index { #write })
            }
        });
        quote! {
            let __len: ::core::primitive::usize = #(#lengths)* { #fixed };
            #head
            #(#writes)*
            ::core::result::Result::Ok(())
        }
    }
}

/// A variant's `count` payload fields, bound by position in its match arm.
fn bindings(count: usize) -> Vec<TokenStream> {
    (0..count)
        .map(|at| {
            let binding = format_ident!("__f{at}");
            quote!(#binding)
        })
        .collect()
}

/// What a field missing from its container holds: its type's value for absent, or its default.
fn absent(field: &Field) -> TokenStream {
    let ty = &field.ty;
    match field.fallback() {
        Fallback::Type => quote!(<#ty as ::cbor_static::Decode<'__de>>::direct_absent),
        Fallback::Default => {
            quote!(|| ::core::result::Result::Ok(::core::default::Default::default()))
        }
        Fallback::Path(path) => quote!(|| ::core::result::Result::Ok(#path())),
    }
}

/// A `skip`ped field's value: its default.
fn skipped(field: &Field) -> TokenStream {
    match field.fallback() {
        Fallback::Type | Fallback::Default => quote!(::core::default::Default::default()),
        Fallback::Path(path) => quote!(#path()),
    }
}
