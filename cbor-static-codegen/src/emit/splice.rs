//! Array-form and sequence structs with `flatten` fields, whose children's elements are spliced into the
//! struct's own array in their places: each child's layout entries and kinds are copied at compile
//! time, as map form's are, so the engine sees one positional struct. Every array-form struct
//! implements `ArrayForm`, which names the shapes those copies take.

use proc_macro2::TokenStream;
use quote::quote;

use super::flatten::flattened;
use super::{Site, Trait};
use crate::model::{Directions, Field, Item, Mode, StructForm};

pub fn splicing(
    item: &Item,
    fields: &[Field],
    (form, mode): (StructForm, Mode),
    directions: Directions,
) -> TokenStream {
    use super::headed::spliced_group;
    use super::structs::written;
    use super::{Body, Only, admitted, codecs, fields_level, helpers, joined, params, part_orders};

    let written = (form == StructForm::Sequence).then(|| written(&quote!(__layout)));
    let own_keys = fields
        .iter()
        .filter(|field| !flattened(field))
        .map(|_| quote!(__p::Key::None));
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let codecs = codecs(item, directions, |which| {
        let (stack, depth) = fields_level(fields, which);
        let Built {
            checks,
            layout,
            kinds,
            counted,
        } = built(fields, site, which);
        let ops = ops(form, which, &counted);
        let group = spliced_group(form, which);
        match which {
            Trait::Encode => {
                let parts = part_orders(fields);
                let admitted = admitted(mode, parts.clone());
                Body {
                    group,
                    kind: quote!(&{
                        let __layout: &'static __p::Layout = #layout;
                        #checks
                        #written
                        #admitted
                        __p::EncKind::Struct { ops: #ops, layout: __layout, kinds: #kinds, field_ptr: ::core::option::Option::None, }
                    }),
                    stack,
                    depth,
                    only: Only::Encode(joined(mode, parts)),
                }
            }
            Trait::Decode => Body {
                group,
                kind: quote!(&{
                    let __layout: &'static __p::Layout = #layout;
                    #checks
                    #written
                    __p::DecKind::Struct { ops: #ops, layout: __layout, kinds: #kinds, drop: __p::drop_fn::<Self>(), }
                }),
                stack,
                depth,
                only: Only::Decode {
                    lead: quote!(__p::Lead::ARRAY),
                },
            },
        }
    });
    let helpers = helpers(item, fields, &params, directions);
    let forms = (form == StructForm::Array).then(|| array_forms(item, fields, directions));
    quote! {
        const __LAYOUT_KEYS: &[__p::Key] = &[#(#own_keys),*];
        #helpers
        #codecs
        #forms
    }
}

/// The ops of a positional `form` in the direction `which`, as `counted` says whether its count
/// decides its omissible fields.
fn ops(form: StructForm, which: Trait, counted: &TokenStream) -> TokenStream {
    match (form, which) {
        (StructForm::Sequence, Trait::Encode) => sequence(counted, &quote!(ENCODE_SEQUENCE)),
        (StructForm::Sequence, Trait::Decode) => sequence(counted, &quote!(DECODE_SEQUENCE)),
        (StructForm::Array | StructForm::Map { .. }, Trait::Encode) => {
            quote!(if #counted { &__p::ENCODE_COUNTED } else { &__p::ENCODE_ARRAY })
        }
        (StructForm::Array | StructForm::Map { .. }, Trait::Decode) => {
            quote!(if #counted { &__p::DECODE_COUNTED } else { &__p::DECODE_ARRAY })
        }
    }
}

/// A splicing sequence's `ops`, behind the assert that no field it splices is omissible.
fn sequence(counted: &TokenStream, ops: &TokenStream) -> TokenStream {
    quote!({
        ::core::assert!(
            !#counted,
            "cbor-static: a `sequence` struct that flattens a struct takes no field the next item's head decides: no `Option` omitted when absent, its own or the flattened struct's, and no flattened `Vec`"
        );
        &__p::#ops
    })
}

/// An array-form struct's `ArrayForm` impls in each direction it derives: the shape of its elements,
/// its flattened fields' in their places, and whether its count decides its omissible fields, its
/// own or a flattened field's.
pub fn array_forms(item: &Item, fields: &[Field], directions: Directions) -> TokenStream {
    use super::marker_impls;
    use crate::model::Key;

    marker_impls(item, directions, |direction| {
        let entries = shape(fields, direction, &quote!(__CborX));
        let counted = counted(fields, direction);
        let skips = fields.iter().any(|field| matches!(field.key, Key::Skipped));
        let array_form = quote! {
            type Entries<__CborX: ::core::marker::Copy + 'static> = #entries;
            const COUNTED: ::core::primitive::bool = #counted;
            const SKIPS: ::core::primitive::bool = #skips;
        };
        [(quote!(ArrayForm), array_form)]
    })
}

/// The storage of one `element` per element of `fields`, each flattened field's in its place.
fn shape(fields: &[Field], direction: &TokenStream, element: &TokenStream) -> TokenStream {
    use super::flatten::storage;

    if fields.iter().any(flattened) {
        storage(fields, &quote!(__p::ArrayForm<#direction>), element)
    } else {
        let count = fields.len();
        quote!([#element; #count])
    }
}

/// Whether `fields`' count decides their omissible fields, their own or a flattened field's: one
/// parenthesized expression.
fn counted(fields: &[Field], direction: &TokenStream) -> TokenStream {
    let own = fields.iter().any(Field::counted);
    let children = fields.iter().filter(|field| flattened(field)).map(|field| {
        let ty = &field.ty;
        quote!(<#ty as __p::ArrayForm<#direction>>::COUNTED)
    });
    quote!((#own #(|| #children)*))
}

/// The checks on a splicing struct's built layout, the layout, its kinds in declaration order, and
/// whether its count decides its omissible fields.
struct Built {
    checks: TokenStream,
    layout: TokenStream,
    kinds: TokenStream,
    counted: TokenStream,
}

/// The layout and kinds of `fields` in the direction `which`. Each field of its own is omissible as its
/// struct's count decides: a counted struct omits its `skip_serializing_if` and `skip`ped fields,
/// any other its absent `Option`s at the end.
fn built(fields: &[Field], site: Site, which: Trait) -> Built {
    use quote::ToTokens as _;

    use super::flatten::{child_layout, kind_runs, runs};

    let (direction, kind) = (&which.marker(), which.kind());
    let reference = quote!(&'static #kind);
    let own = fields.iter().any(Field::counted);
    let counted = counted(fields, direction);
    let runs = runs(
        fields,
        |field| child_layout(field, which),
        |field| {
            let when_counted = field.omitted_by_place(true);
            let otherwise = field.omitted_by_place(own);
            quote!(if #counted { #when_counted } else { #otherwise })
        },
    );
    let kinds = kind_runs(fields, site, which, |field| which.kinds(&field.ty));
    let places = shape(fields, direction, &quote!(__p::FieldLayout));
    let entries = quote!(__p::entries::<#places>(0, &[#(#runs),*]));
    let children = fields.iter().filter(|field| flattened(field)).map(|field| {
        let ty = field.ty.to_token_stream();
        let layout = child_layout(field, which);
        quote!(::core::assert!(
            !#counted || <#ty as __p::ArrayForm<#direction>>::COUNTED || !__p::holds_omissible(#layout),
            "cbor-static: a struct whose element count decides its omissible fields flattens one whose `Option`s are null or truncated instead"
        );
        ::core::assert!(
            !<#ty as __p::ArrayForm<#direction>>::SKIPS,
            "cbor-static: a flattened struct takes no `skip`ped field, which would sit among its parent's elements"
        );)
    });
    Built {
        checks: quote! {
            ::core::assert!(__layout.fields.len() <= 64, "cbor-static: a struct has at most 64 fields, those of its flattened fields included");
            #(#children)*
        },
        layout: quote!(&const { __p::Layout { names: &[], fields: __p::as_slice(&const { #entries }) } }),
        kinds: {
            let storage = shape(fields, direction, &reference);
            quote!(__p::as_slice(&const { __p::gathered::<#reference, #storage>(&[#(#kinds),*]) }))
        },
        counted,
    }
}
