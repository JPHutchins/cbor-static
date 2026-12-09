//! How an encoding refuses an `AnyTag` whose tag number an entry before it claims, which a decoder
//! would give that entry: through the decoder's leads when the type derives both directions without
//! type parameters, else at compile time, refusing an `AnyTag` such an entry may stand before.

use proc_macro2::TokenStream;
use quote::quote;

use super::by_keys;
use super::forms::variant_lead;
use super::headed::lead;
use super::params::generic;
use super::static_type;
use crate::Directions;
use crate::model::{EnumForm, Field, Item, Key, Payload, Shape, StructForm, Variant};

/// Why an untagged enum that only encodes, or has type parameters, holds no `AnyTag` after its
/// first variant.
const UNTAGGED_UNCHECKED: &str = "cbor-static: an `AnyTag` after an untagged enum's first variant needs the enum to derive `Cbor` (both directions in one derive), without type parameters, so that encoding it refuses the tag numbers the variants before it claim";

/// Why a `sequence` struct that only encodes, or has type parameters, holds no `AnyTag` after a
/// field the next item's head decides.
const SEQUENCE_UNCHECKED: &str = "cbor-static: an `AnyTag` after a field the next item's head decides needs the `sequence` struct to derive `Cbor` (both directions in one derive), without type parameters, so that encoding it refuses the tag numbers those fields claim";

/// Why a flattened collection's elements hold no `AnyTag`.
pub const GROUPED: &str = "cbor-static: a flattened collection's elements hold no `AnyTag`, whose encoding could not refuse the tag numbers the fields before it claim";

/// Where an encoding finds the leads that claim tag numbers.
pub enum Claims {
    /// In the layout of the decode kind `decoder` names, whose ops these leads choose.
    Decoded { decoder: TokenStream },
    /// A `by_keys` enum's: in its decoder, the `'static` self `decoder` names, which also says
    /// which map variants a decoder reaches first.
    Keyed { decoder: TokenStream },
    /// Nowhere, so an `AnyTag` such a lead may stand before is refused.
    Unchecked,
}

/// An encode kind's ops and layout, behind the statements they need.
pub struct Encoded {
    pub prelude: TokenStream,
    pub ops: TokenStream,
    pub layout: TokenStream,
}

impl Claims {
    /// The claims `item`'s encoding can check: through its `'static` self's `decoder` trait.
    pub fn of(item: &Item, directions: Directions, decoder: &TokenStream) -> Self {
        if let (
            Shape::Enum {
                form: EnumForm::Untagged { by_keys: true },
                ..
            },
            Directions::Both,
        ) = (&item.shape, directions)
        {
            return Self::Keyed {
                decoder: by_keys::decoder(item),
            };
        }
        match directions {
            Directions::Both if !generic(item) => {
                let ty = static_type(item);
                Self::Decoded {
                    decoder: quote!(<#ty as #decoder>),
                }
            }
            Directions::Both | Directions::Encode | Directions::Decode => Self::Unchecked,
        }
    }
}

/// An untagged enum's encode ops and layout: when a variant's lead takes the tag numbers no other
/// takes, the claimed ops over its decoder's layout, as narrow as that is.
pub fn untagged(
    form: &EnumForm,
    variants: &[Variant],
    claims: &Claims,
    (ops, layout): (&TokenStream, &TokenStream),
) -> Encoded {
    match (form, claims) {
        (EnumForm::Untagged { by_keys: true }, Claims::Keyed { decoder }) => {
            by_keys::encoded(variants, decoder, (ops, layout))
        }
        (EnumForm::Untagged { by_keys: true }, Claims::Decoded { .. } | Claims::Unchecked) => {
            Encoded {
                prelude: quote!(::core::compile_error!("cbor-static: a `by_keys` enum derives `Cbor`, both directions in one derive, so that encoding refuses a map whose keys a variant before its own accepts");),
                ops: quote!(&#ops),
                layout: layout.clone(),
            }
        }
        (EnumForm::Untagged { .. }, Claims::Decoded { decoder }) => {
            let leads: Vec<TokenStream> = variants
                .iter()
                .map(|variant| variant_lead(variant, &quote!(::cbor_static::Decode<'static>)))
                .collect();
            Encoded {
                prelude: quote! {
                    let __claims = #(#leads.holds_other_tags())||*;
                    let __narrow = __p::Lead::narrow_enough(&[#(#leads),*]);
                },
                ops: quote!(if !__claims {
                    &#ops
                } else if __narrow {
                    &__p::ENCODE_UNTAGGED_CLAIMED_NARROW
                } else {
                    &__p::ENCODE_UNTAGGED_CLAIMED
                }),
                layout: claimed_layout(decoder, layout),
            }
        }
        (EnumForm::Untagged { .. }, Claims::Unchecked) => Encoded {
            prelude: unchecked(
                variants
                    .iter()
                    .skip(1)
                    .filter_map(|variant| match &variant.payload {
                        Payload::Newtype(field) => Some(&**field),
                        Payload::Unit | Payload::Struct(_) | Payload::Positional(_) => None,
                    }),
                UNTAGGED_UNCHECKED,
            ),
            ops: quote!(&#ops),
            layout: layout.clone(),
        },
        (
            EnumForm::External
            | EnumForm::Index
            | EnumForm::CborTag
            | EnumForm::Internal { .. }
            | EnumForm::Adjacent { .. },
            _,
        )
        | (EnumForm::Untagged { .. }, Claims::Keyed { .. }) => Encoded {
            prelude: TokenStream::new(),
            ops: quote!(&#ops),
            layout: layout.clone(),
        },
    }
}

/// A head-decided sequence's encode ops and layout: when a field's lead takes the tag numbers no
/// other takes, the claimed ops over its decoder's layout, as narrow as that is.
pub fn sequence(
    (form, fields): (StructForm, &[Field]),
    claims: &Claims,
    (ops, layout): (&TokenStream, &TokenStream),
) -> Encoded {
    let decided = fields.iter().any(|field| field.counted);
    match (form, claims) {
        (StructForm::Sequence, Claims::Decoded { decoder }) if decided => {
            let leads: Vec<TokenStream> = fields
                .iter()
                .map(|field| lead(field, &quote!(::cbor_static::Decode<'static>)))
                .collect();
            let decided = fields
                .iter()
                .zip(&leads)
                .filter(|(field, _)| field.counted)
                .map(|(_, lead)| quote!(#lead.holds_tags()));
            Encoded {
                prelude: quote! {
                    let __claims = #(#leads.holds_other_tags())||*;
                    let __narrow = !(#(#decided)||*);
                },
                ops: quote!(if !__claims {
                    #ops
                } else if __narrow {
                    &__p::ENCODE_SEQUENCE_HEADED_CLAIMED_NARROW
                } else {
                    &__p::ENCODE_SEQUENCE_HEADED_CLAIMED
                }),
                layout: claimed_layout(decoder, layout),
            }
        }
        (StructForm::Sequence, Claims::Unchecked) if decided => Encoded {
            prelude: unchecked(
                fields.iter().skip_while(|field| !field.counted).skip(1),
                SEQUENCE_UNCHECKED,
            ),
            ops: ops.clone(),
            layout: layout.clone(),
        },
        (StructForm::Map { .. } | StructForm::Array | StructForm::Sequence, _) => Encoded {
            prelude: TokenStream::new(),
            ops: ops.clone(),
            layout: layout.clone(),
        },
    }
}

/// Refuses an `AnyTag` among `fields` at compile time.
pub fn unchecked<'a>(fields: impl Iterator<Item = &'a Field>, message: &str) -> TokenStream {
    fields
        .filter(|field| {
            field.with_module.is_none() && !field.bytes && !matches!(field.key, Key::Skipped)
        })
        .map(|field| {
            let ty = &field.ty;
            quote!(assert!(!__p::holds_any_tag(<#ty as ::cbor_static::Encode>::ENCODE), #message);)
        })
        .collect()
}

/// Where the claimed ops find the leads: the decoder's layout, whose names hold them.
fn claimed_layout(decoder: &TokenStream, layout: &TokenStream) -> TokenStream {
    quote!(if __claims {
        match #decoder::DECODE.layout() {
            ::core::option::Option::Some(__layout) => __layout,
            ::core::option::Option::None => {
                ::core::panic!("cbor-static: the decoder holds no layout whose leads claim tag numbers")
            }
        }
    } else {
        #layout
    })
}
