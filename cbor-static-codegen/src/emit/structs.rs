//! Structs as maps keyed by text, integer or `keys = Label`, or as positional arrays.

use proc_macro2::TokenStream;
use quote::quote;
use syn::Ident;

use super::{Body, Only, Placed, Site, Trait, admitted, codecs, joined, params, part_orders};
use crate::model::{Directions, Field, Item, Mode, StructForm};

pub fn structure(
    item: &Item,
    fields: &[Field],
    (form, mode): (StructForm, Mode),
    directions: Directions,
) -> TokenStream {
    use quote::format_ident;

    use super::claims::{self, Claims, Encoded};
    use super::headed::{Leads, decode_layout, group};
    use super::{arranged, field_kinds, fields_level, helpers, ordered};

    let name = format_ident!("__LAYOUT");
    let sort = match form {
        StructForm::Map { .. } => mode,
        StructForm::Array | StructForm::Sequence => Mode::Declared,
    };
    let Placed {
        consts: layout_consts,
        reference: layout,
        fields: placed,
    } = placed(item, fields, form, (&name, sort));
    let Forms {
        encode: encode_ops,
        decode: decode_ops,
        lead,
    } = forms(form, fields.iter().any(Field::counted), &layout);
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let Encoded {
        prelude: claims_prelude,
        ops: claimed_ops,
        layout: claimed_layout,
    } = claims::sequence(
        (form, fields),
        &Claims::of(
            item,
            directions,
            &quote!(::cbor_static::SequenceDecode<'static>),
        ),
        (&encode_ops, &layout),
    );
    let codecs = codecs(item, directions, |which| {
        let (stack, depth) = fields_level(fields, which);
        let kinds = arranged(&name, sort, &field_kinds(fields, site, which));
        let group = group(form, fields, &placed, which);
        match which {
            Trait::Encode => {
                let parts = part_orders(fields);
                let checks = admitted(mode, parts.clone());
                Body {
                    group,
                    kind: quote!(&{ #checks #claims_prelude __p::EncKind::Struct { ops: #claimed_ops, layout: #claimed_layout, kinds: #kinds, field_ptr: ::core::option::Option::None } }),
                    stack,
                    depth,
                    only: Only::Encode(match form {
                        StructForm::Map { .. } => ordered(mode),
                        StructForm::Array | StructForm::Sequence => joined(mode, parts),
                    }),
                }
            }
            Trait::Decode => {
                let Leads { prelude, layout } = decode_layout(form, fields, (&layout, &placed));
                Body {
                    group,
                    kind: quote!(&{ #prelude __p::DecKind::Struct { ops: #decode_ops, layout: #layout, kinds: #kinds, drop: __p::drop_fn::<Self>() } }),
                    stack,
                    depth,
                    only: Only::Decode { lead: lead.clone() },
                }
            }
        }
    });
    let forms = form_impls(item, fields, form, directions);
    let helpers = helpers(item, fields, &params, directions);
    quote! {
        #layout_consts
        #forms
        #helpers
        #codecs
    }
}

/// The struct's layout named `name`, its fields in `sort` order: placed in the struct itself when
/// it is generic, else in its `'static` self.
fn placed(item: &Item, fields: &[Field], form: StructForm, (name, sort): (&Ident, Mode)) -> Placed {
    use super::{generic, key, layout, static_type};
    use crate::model::omitted;

    let inline = generic(item);
    let placed_in = if inline {
        quote!(Self)
    } else {
        static_type(item)
    };
    layout(
        name,
        fields
            .iter()
            .zip(omitted(
                fields,
                matches!(form, StructForm::Array | StructForm::Sequence),
            ))
            .map(|(field, omitted)| {
                let member = &field.member;
                (
                    key(&field.key),
                    quote!(::core::mem::offset_of!(#placed_in, #member)),
                    omitted,
                )
            }),
        sort,
        inline,
    )
}

/// A struct's `keys = Label` check, and its form's `MapForm` and `Flat`, or `ArrayForm`, impls.
fn form_impls(
    item: &Item,
    fields: &[Field],
    form: StructForm,
    directions: Directions,
) -> TokenStream {
    use super::splice::array_forms;
    use super::{flat, marker_impls};

    let labels = labels(fields);
    let impls = match form {
        StructForm::Map { .. } => marker_impls(item, directions, |_| {
            [
                (quote!(MapForm), TokenStream::new()),
                (quote!(Flat), flat(fields.len())),
            ]
        }),
        StructForm::Array => array_forms(item, fields, directions),
        StructForm::Sequence => TokenStream::new(),
    };
    quote!(#labels #impls)
}

/// A unit struct, as `()`, or a newtype or `transparent` struct, as its `field`: the wrapped
/// type's descriptor, behind a const assert that the struct is laid out as that type. A decoded
/// value drops as the wrapper, which may have its own `Drop`. It commits to its field's key order,
/// or in `mode`, to that one, which makes it a deterministic root of the field.
pub fn transparent(
    item: &Item,
    field: Option<&Field>,
    mode: Mode,
    directions: Directions,
) -> TokenStream {
    use quote::ToTokens as _;

    use super::{field_child, field_kind, via, withs};

    let (ty, coding, offset) = field.map_or_else(
        || (quote!(()), (false, None), quote!(0)),
        |field| {
            let member = &field.member;
            (
                field.ty.to_token_stream(),
                field.coding(),
                quote!(::core::mem::offset_of!(Self, #member)),
            )
        },
    );
    let fields = field.map_or_default(core::slice::from_ref);
    let (bytes, _) = coding;
    let with = field.is_some_and(|field| field.with_module.is_some());
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let wraps = quote!(::core::assert!(
        __p::wraps::<Self, #ty>(#offset),
        "cbor-static: a unit or newtype struct must be laid out as what it wraps"
    ););
    let codecs = codecs(item, directions, |which| {
        let (stack, depth) = field_child(&ty, (bytes, with), which);
        let kind = field_kind(
            &ty,
            coding,
            field.and_then(|field| via(field, site, which)).as_ref(),
            which,
        );
        match which {
            Trait::Encode => {
                let parts = part_orders(fields);
                let checks = admitted(mode, parts.clone());
                Body {
                    kind: quote!({ #wraps #checks #kind }),
                    stack,
                    depth,
                    only: Only::Encode(joined(mode, parts)),
                    group: TokenStream::new(),
                }
            }
            Trait::Decode => Body {
                kind: quote!({
                    #wraps
                    if ::core::mem::needs_drop::<Self>() {
                        &#kind.dropped_by(__p::drop_fn::<Self>())
                    } else {
                        #kind
                    }
                }),
                stack,
                depth,
                only: Only::Decode {
                    lead: match (bytes, with) {
                        (_, true) => quote!(__p::Lead::ANY),
                        (true, false) => quote!(__p::Lead::BYTES),
                        (false, false) => {
                            let path = which.path();
                            quote!(<#ty as #path>::LEAD)
                        }
                    },
                },
                group: TokenStream::new(),
            },
        }
    });
    let withs = withs(item, &item.ident, fields, directions);
    quote! {
        #withs
        #codecs
    }
}

/// A borrow of each field, which rustc refuses (E0793) in a struct packed below its field's
/// alignment, since the engine reads and writes a field through a pointer aligned for it.
pub fn aligned(item: &Item) -> Option<TokenStream> {
    use quote::quote_spanned;
    use syn::{Index, Member};

    use super::{Params, located};
    use crate::model::Shape;

    let ident = &item.ident;
    let Params {
        declared,
        named,
        bounds,
        ..
    } = params(item);
    let borrows = match &item.shape {
        Shape::Struct { .. } | Shape::Newtype { .. } => {
            item.shape.fields().into_iter().map(|field| {
                let span = located(&field.ty);
                let member = match field.member.clone() {
                    Member::Named(name) => Member::Named(name),
                    Member::Unnamed(Index { index, .. }) => Member::Unnamed(Index { index, span }),
                };
                quote_spanned!(span=> let _ = &__value.#member;)
            })
        }
        Shape::Unit | Shape::Enum { .. } => return None,
    };
    Some(quote! {
        trait __Aligned {
            fn __aligned(__value: &Self);
        }
        impl #declared __Aligned for #ident #named #bounds {
            fn __aligned(__value: &Self) { #(#borrows)* }
        }
    })
}

/// What a struct's form chooses: its encode ops, its decode ops (for a map, those its layout's
/// keys need; for an array, whether its element count decides its omissible fields; for a
/// sequence, whether the next item's head does), and the class of its first byte.
struct Forms {
    encode: TokenStream,
    decode: TokenStream,
    lead: TokenStream,
}

fn forms(form: StructForm, counted: bool, layout: &TokenStream) -> Forms {
    use crate::model::Unknown;

    match form {
        StructForm::Map { unknown } => {
            let deny = unknown == Unknown::Deny;
            Forms {
                encode: quote!(__p::encode_ops(#layout)),
                decode: quote!(__p::map_ops(#layout, #deny)),
                lead: quote!(__p::Lead::MAP),
            }
        }
        StructForm::Array if counted => Forms {
            encode: quote!(&__p::ENCODE_COUNTED),
            decode: quote!(&__p::DECODE_COUNTED),
            lead: quote!(__p::Lead::ARRAY),
        },
        StructForm::Array => Forms {
            encode: quote!(&__p::ENCODE_ARRAY),
            decode: quote!(&__p::DECODE_ARRAY),
            lead: quote!(__p::Lead::ARRAY),
        },
        StructForm::Sequence if counted => Forms {
            encode: quote!(&__p::ENCODE_SEQUENCE_HEADED),
            decode: quote!(if __narrow {
                &__p::DECODE_SEQUENCE_HEADED_NARROW
            } else {
                &__p::DECODE_SEQUENCE_HEADED
            }),
            lead: TokenStream::new(),
        },
        StructForm::Sequence => {
            let written = written(layout);
            Forms {
                encode: quote!({ #written &__p::ENCODE_SEQUENCE }),
                decode: quote!({ #written &__p::DECODE_SEQUENCE }),
                lead: TokenStream::new(),
            }
        }
    }
}

/// The assert that a sequence's `layout` holds a field it always writes: else its encoding may be
/// no bytes at all, which no decoder reads unless the next item's head decides every field.
pub fn written(layout: &TokenStream) -> TokenStream {
    quote!(::core::assert!(
        __p::holds_written(#layout),
        "cbor-static: a `sequence` struct needs a field it always writes, or its encoding may be empty"
    );)
}

/// For `keys = Label`, a match over `Label` that names each field's variant once: a variant
/// without a field is E0004, and a field without a variant E0599.
fn labels(fields: &[Field]) -> Option<TokenStream> {
    use crate::model::Key;

    let (labels, variants): (Vec<_>, Vec<_>) = fields
        .iter()
        .filter_map(|field| match &field.key {
            Key::Label { label, variant } => Some((label, variant)),
            Key::Text(_)
            | Key::Int(_)
            | Key::Position
            | Key::Skipped
            | Key::Flattened
            | Key::Repeated
            | Key::Other => None,
        })
        .unzip();
    labels.first().map(|label| {
        quote!(const _: fn(#label) = |__label| match __label { #(#label::#variants)|* => {} };)
    })
}
