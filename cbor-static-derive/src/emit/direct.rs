//! The direct path's hooks: straight-line reads and writes for the shapes it covers, in force
//! only when every field's type is covered too, which each type's own const says.

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use super::Trait;
use crate::model::{
    EnumForm, Fallback, Field, Item, Key, Mode, Payload, Shape, StructForm, Unknown, Variant,
};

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

/// Fields read and written as map entries under integer keys, each at its index in the layout,
/// which holds the keys: the keyed ones by key, the skipped ones defaulted.
struct Keyed<'a> {
    fields: Vec<(u8, &'a Field)>,
    deny: bool,
}

/// Fields read and written as consecutive elements: the kept ones in order, the skipped ones
/// defaulted.
struct Positional<'a> {
    kept: Vec<&'a Field>,
    skipped: Vec<&'a Field>,
}

fn covered(item: &Item) -> Option<Covered<'_>> {
    match &item.shape {
        Shape::Struct {
            fields,
            form: StructForm::Array,
            order: Mode::Declared,
        } => positional(fields).map(Covered::Array),
        Shape::Struct {
            fields,
            form: StructForm::Map { unknown },
            order: Mode::Declared,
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

fn keyed(fields: &[Field], deny: bool) -> Option<Keyed<'_>> {
    fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            (matches!(field.key, Key::Int(_) | Key::Label { .. } | Key::Skipped) && coded_alone(field))
                .then(|| Some((u8::try_from(index).ok()?, field)))
                .flatten()
        })
        .collect::<Option<_>>()
        .map(|fields| Keyed { fields, deny })
}

/// A field coded by its type alone: no `bytes`, bound, `with` or `skip_serializing_if`.
fn plain(field: &Field) -> bool {
    matches!(field.key, Key::Position | Key::Skipped) && !field.counted && coded_alone(field)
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
                    ::core::result::Result::Ok(value)
                },
                TokenStream::new(),
            )
        }
        Covered::Map(fields) => (
            fields.read(
                &quote!(Self),
                &quote!(const { <Self as ::cbor_static::Decode<'de>>::DECODE.layout() }),
            ),
            TokenStream::new(),
        ),
        Covered::Newtype(Field { member, ty, .. }) => (
            quote! {
                <#ty as ::cbor_static::Decode<'de>>::direct_read(__reader).map(|value| Self { #member: value })
            },
            quote! {
                fn direct_absent() -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
                    <#ty as ::cbor_static::Decode<'de>>::direct_absent().map(|value| Self { #member: value })
                }
            },
        ),
        Covered::Unit => (
            quote!(<() as ::cbor_static::Decode<'de>>::direct_read(__reader).map(|()| Self)),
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
                            let value = Self::#ident {
                                #member: __items.payload(__reader, <#ty as ::cbor_static::Decode<'de>>::direct_read)?,
                            };
                            __items.finish(__reader)?;
                            ::core::result::Result::Ok(value)
                        }
                    },
                    Arm::Keyed(fields) => {
                        let read = fields.read(
                            &quote!(Self::#ident),
                            &quote!(const { <Self as ::cbor_static::Decode<'de>>::DECODE.payload_layout(#index as usize) }),
                        );
                        quote! {
                            __p::direct::Variant::Payload(#index, mut __items) => {
                                let value = __items.payload(__reader, |__reader| { #read })?;
                                __items.finish(__reader)?;
                                ::core::result::Result::Ok(value)
                            }
                        }
                    }
                    Arm::Positional(fields) => {
                        let read = fields.read(&quote!(Self::#ident), &format_ident!("__fields"));
                        quote! {
                            __p::direct::Variant::Payload(#index, mut __items) => {
                                let mut __fields = __items.fields(__reader);
                                #read
                                __items.finish(__reader)?;
                                ::core::result::Result::Ok(value)
                            }
                        }
                    }
                }
            });
            (
                quote! {
                    match __reader.variant(const { <Self as ::cbor_static::Decode<'de>>::DECODE.layout() }, &[#(#payloads),*])? {
                        #(#arms)*
                        _ => ::core::result::Result::Err(::cbor_static::ErrorKind::Unsupported),
                    }
                },
                TokenStream::new(),
            )
        }
    };
    quote! {
        const DIRECT_DECODE: bool = true #(&& <#tys as ::cbor_static::Decode<'de>>::DIRECT_DECODE)*;
        fn direct_read(__reader: &mut __p::direct::Reader<'de>) -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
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
                &quote!(writer.array(len)?;),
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
            quote!(::cbor_static::Encode::direct_write(&self.#member, writer)),
            quote! {
                fn direct_absent(&self) -> bool {
                    ::cbor_static::Encode::direct_absent(&self.#member)
                }
            },
        ),
        Covered::Unit => (
            quote!(::cbor_static::Encode::direct_write(&(), writer)),
            TokenStream::new(),
        ),
        Covered::Index(variants) => {
            let arms = variants.iter().map(|(index, Variant { ident, .. }, arm)| {
                let index = u8::try_from(*index).unwrap_or(u8::MAX);
                let head = |len| quote!(writer.variant_array(const { <Self as ::cbor_static::Encode>::ENCODE.layout() }, #index, #len)?;);
                let head_two = head(quote!(2));
                match arm {
                    Arm::Unit => quote! {
                        Self::#ident => writer.variant(const { <Self as ::cbor_static::Encode>::ENCODE.layout() }, #index),
                    },
                    Arm::Newtype(Field { member, .. }) => quote! {
                        Self::#ident { #member: value } => {
                            #head_two
                            ::cbor_static::Encode::direct_write(value, writer)
                        }
                    },
                    Arm::Keyed(fields) => {
                        let members: Vec<_> = fields.kept().map(|(_, field)| &field.member).collect();
                        let bindings: Vec<TokenStream> = (0..members.len())
                            .map(|at| {
                                let binding = format_ident!("__f{at}");
                                quote!(#binding)
                            })
                            .collect();
                        let write = fields.write(
                            &bindings,
                            &quote!(const { <Self as ::cbor_static::Encode>::ENCODE.payload_layout(#index as usize) }),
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
                        let bindings: Vec<TokenStream> = (0..fields.kept.len())
                            .map(|at| {
                                let binding = format_ident!("__f{at}");
                                quote!(#binding)
                            })
                            .collect();
                        let write = fields.write(&bindings, &head(quote!(1 + len)));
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
        const DIRECT_ENCODE: bool = true #(&& <#tys as ::cbor_static::Encode>::DIRECT_ENCODE)*;
        fn direct_write(&self, writer: &mut __p::direct::Writer<'_>) -> ::core::result::Result<(), ::cbor_static::ErrorKind> {
            #body
        }
        #absent
    }
}

impl Positional<'_> {
    /// Reads the fields from `items` into `value`, built by `ctor`, and ends `items`.
    fn read(&self, ctor: &TokenStream, items: &Ident) -> TokenStream {
        let reads = self.kept.iter().map(|Field { member, ty, fallback, .. }| {
            let absent = match fallback {
                Fallback::Type => quote!(<#ty as ::cbor_static::Decode<'de>>::direct_absent),
                Fallback::Default => {
                    quote!(|| ::core::result::Result::Ok(::core::default::Default::default()))
                }
                Fallback::Path(path) => quote!(|| ::core::result::Result::Ok(#path())),
            };
            quote!(#member: #items.field(__reader, <#ty as ::cbor_static::Decode<'de>>::direct_read, #absent)?)
        });
        let defaults = self.skipped.iter().map(
            |Field {
                 member, fallback, ..
             }| {
                let value = match fallback {
                    Fallback::Type | Fallback::Default => {
                        quote!(::core::default::Default::default())
                    }
                    Fallback::Path(path) => quote!(#path()),
                };
                quote!(#member: #value)
            },
        );
        let finish = if self.skipped.is_empty() {
            quote!(finish)
        } else {
            quote!(finish_before_skipped)
        };
        quote! {
            let value = #ctor { #(#reads,)* #(#defaults,)* };
            #items.#finish(__reader)?;
        }
    }

    /// Writes `head`, which names the count of fields as `len`, then the kept fields, each
    /// reached by its expression in `values`, up to the last present trailing `Option`.
    fn write(&self, values: &[TokenStream], head: &TokenStream) -> TokenStream {
        let fixed = self
            .kept
            .iter()
            .rposition(|field| !field.omit_if_absent)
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
            let write = quote!(::cbor_static::Encode::direct_write(#value, writer)?;);
            if index < fixed {
                write
            } else {
                quote!(if len > #index { #write })
            }
        });
        quote! {
            let len: usize = #(#lengths)* { #fixed };
            #head
            #(#writes)*
            ::core::result::Result::Ok(())
        }
    }
}

impl Keyed<'_> {
    fn kept(&self) -> impl Iterator<Item = &(u8, &Field)> {
        self.fields
            .iter()
            .filter(|(_, field)| !matches!(field.key, Key::Skipped))
    }

    fn types(&self) -> Vec<&syn::Type> {
        self.kept().map(|(_, field)| &field.ty).collect()
    }

    /// Reads the entries of a map, whose keys `layout` holds, into `value`, built by `ctor`.
    fn read(&self, ctor: &TokenStream, layout: &TokenStream) -> TokenStream {
        let deny = self.deny;
        let slot = |index: &u8| format_ident!("__v{index}");
        let slots = self.kept().map(|(index, _)| slot(index));
        let arms = self.kept().map(|(index, Field { ty, .. })| {
            let slot = slot(index);
            quote!(#index => #slot = ::core::option::Option::Some(<#ty as ::cbor_static::Decode<'de>>::direct_read(__reader)?),)
        });
        let values = self.fields.iter().map(|(index, Field { member, ty, key, fallback, .. })| {
            let value = match (key, fallback) {
                (Key::Skipped, Fallback::Type | Fallback::Default) => quote!(::core::default::Default::default()),
                (Key::Skipped, Fallback::Path(path)) => quote!(#path()),
                (_, fallback) => {
                    let absent = match fallback {
                        Fallback::Type => quote!(<#ty as ::cbor_static::Decode<'de>>::direct_absent),
                        Fallback::Default => quote!(|| ::core::result::Result::Ok(::core::default::Default::default())),
                        Fallback::Path(path) => quote!(|| ::core::result::Result::Ok(#path())),
                    };
                    let slot = slot(index);
                    quote!(__entries.take(__reader, #index, #slot, #absent)?)
                }
            };
            quote!(#member: #value)
        });
        let _ = (arms, layout);
        let keyed = self.kept().map(|(index, Field { ty, key, .. })| {
            let slot = slot(index);
            let pattern = match key {
                Key::Int(n) if *n >= 0 => { let n = n.unsigned_abs(); quote!(__p::direct::Key::Uint(#n)) }
                Key::Int(n) => { let n = n.unsigned_abs() - 1; quote!(__p::direct::Key::Nint(#n)) }
                _ => quote!(__p::direct::Key::Other(_)),
            };
            quote!(#pattern => __entries.once(__reader, #index, &mut #slot, <#ty as ::cbor_static::Decode<'de>>::direct_read)?,)
        });
        quote! {
            let mut __entries = __reader.map()?;
            #(let mut #slots = ::core::option::Option::None;)*
            while let ::core::option::Option::Some(__key) = __entries.key(__reader)? {
                match __key {
                    #(#keyed)*
                    __key => __entries.unknown::<#deny>(__reader, __key)?,
                }
            }
            let value = #ctor { #(#values,)* };
            __entries.finish(__reader);
            ::core::result::Result::Ok(value)
        }
    }

    /// Writes the map, whose keys `layout` holds, with an entry per kept field, each reached by its
    /// expression in `values`, except an absent one that `skip_serializing_if` omits.
    fn write(&self, values: &[TokenStream], layout: &TokenStream) -> TokenStream {
        let kept: Vec<_> = self.kept().collect();
        let fixed = kept.iter().filter(|(_, field)| !field.omit_if_absent).count();
        let omitted = kept.iter().zip(values).filter(|((_, field), _)| field.omit_if_absent).map(|(_, value)| {
            quote!(+ usize::from(!::cbor_static::Encode::direct_absent(#value)))
        });
        let writes = kept.iter().zip(values).map(|((index, field), value)| {
            let write = quote! {
                writer.key(#layout, #index)?;
                ::cbor_static::Encode::direct_write(#value, writer)?;
            };
            if field.omit_if_absent {
                quote!(if !::cbor_static::Encode::direct_absent(#value) { #write })
            } else {
                write
            }
        });
        quote! {
            writer.map(#fixed #(#omitted)*)?;
            #(#writes)*
            ::core::result::Result::Ok(())
        }
    }
}
