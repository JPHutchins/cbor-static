//! Array-form structs with `flatten` fields, whose children's elements are spliced into the
//! struct's own array in their places: each child's layout entries and kinds are copied at compile
//! time, as map form's are, so the engine sees one positional struct. Every array-form struct
//! implements `ArrayForm`, which names the shapes those copies take.

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};

use super::flatten::{child_layout, flattened, name, storage};
use super::{
    Body, Order, Params, Site, Trait, admitted, derives, field_decode, field_encode, field_stack,
    helpers, impls, joined, level, params, part_order,
};
use crate::Directions;
use crate::model::{Field, Item, Key, Mode};

pub fn splicing(item: &Item, fields: &[Field], mode: Mode, directions: Directions) -> TokenStream {
    let own_keys = fields
        .iter()
        .filter(|field| !flattened(field))
        .map(|_| quote!(__p::Key::None));
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let encode = impls(item, directions, Trait::Encode, |path| {
        let (stack, depth) = level(
            fields
                .iter()
                .map(|field| field_stack(field, Trait::Encode, path)),
        );
        let parts = fields
            .iter()
            .filter_map(|field| Some((name(field), part_order(field, path)?)));
        let Built {
            checks,
            layout,
            kinds,
            counted,
        } = built(
            fields,
            (&quote!(__p::Encoding), Trait::Encode, path),
            (
                quote!(&'static __p::EncKind),
                kinds(fields, site, (Trait::Encode, path)),
            ),
        );
        let ordered = admitted(mode, parts.clone());
        Body {
            kind: quote!(&{
                let layout: &'static __p::Layout = #layout;
                #checks
                #ordered
                __p::EncKind::Struct {
                    ops: if #counted { &__p::ENCODE_COUNTED } else { &__p::ENCODE_ARRAY },
                    layout,
                    kinds: #kinds,
                    field_ptr: None,
                }
            }),
            stack,
            depth,
            lead: TokenStream::new(),
            order: joined(mode, parts.map(|(_, part)| part)),
        }
    });
    let decode = impls(item, directions, Trait::Decode, |path| {
        let (stack, depth) = level(
            fields
                .iter()
                .map(|field| field_stack(field, Trait::Decode, path)),
        );
        let Built {
            checks,
            layout,
            kinds,
            counted,
        } = built(
            fields,
            (&quote!(__p::Decoding), Trait::Decode, path),
            (
                quote!(&'static __p::DecKind),
                kinds(fields, site, (Trait::Decode, path)),
            ),
        );
        Body {
            kind: quote!(&{
                let layout: &'static __p::Layout = #layout;
                #checks
                __p::DecKind::Struct {
                    ops: if #counted { &__p::DECODE_COUNTED } else { &__p::DECODE_ARRAY },
                    layout,
                    kinds: #kinds,
                    drop: __p::drop_fn::<Self>(),
                }
            }),
            stack,
            depth,
            lead: quote!(__p::Lead::ARRAY),
            order: Order::default(),
        }
    });
    let helpers = helpers(item, fields, &params, directions);
    let forms = array_forms(item, fields, directions);
    quote! {
        const LAYOUT_KEYS: &[__p::Key] = &[#(#own_keys),*];
        #helpers
        #encode
        #decode
        #forms
    }
}

/// An array-form struct's `ArrayForm` impls in each direction it derives: the shape of its elements,
/// its flattened fields' in their places, and whether its count decides its omissible fields, its
/// own or a flattened field's.
pub fn array_forms(item: &Item, fields: &[Field], directions: Directions) -> TokenStream {
    let Params {
        declared,
        named,
        bounds,
        ..
    } = params(item);
    let ident = &item.ident;
    let own = fields.iter().any(|field| field.counted);
    [
        (Trait::Encode, quote!(__p::Encoding)),
        (Trait::Decode, quote!(__p::Decoding)),
    ]
    .into_iter()
    .filter(|(which, _)| derives(directions, *which))
    .map(|(_, direction)| {
        let form = quote!(__p::ArrayForm<#direction>);
        let entries = if fields.iter().any(flattened) {
            storage(fields, &form, &quote!(__CborX))
        } else {
            let count = fields.len();
            quote!([__CborX; #count])
        };
        let counted =
            fields
                .iter()
                .filter(|field| flattened(field))
                .fold(quote!(#own), |any, field| {
                    let ty = &field.ty;
                    quote!(#any || <#ty as #form>::COUNTED)
                });
        let skips = fields.iter().any(|field| matches!(field.key, Key::Skipped));
        quote! {
            impl #declared #form for #ident #named #bounds {
                type Entries<__CborX: Copy + 'static> = #entries;
                const COUNTED: bool = #counted;
                const SKIPS: bool = #skips;
            }
        }
    })
    .collect()
}

/// Each field's run of kinds in the direction `which`: its own, or a flattened field's type's.
fn kinds(fields: &[Field], site: Site, (which, path): (Trait, &TokenStream)) -> Vec<TokenStream> {
    fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let ty = &field.ty;
            match (flattened(field), which) {
                (true, Trait::Encode) => quote!(__p::EncKind::kinds(<#ty as #path>::ENCODE)),
                (true, Trait::Decode) => quote!(__p::DecKind::kinds(<#ty as #path>::DECODE)),
                (false, Trait::Encode) => {
                    let kind = field_encode(field, site, path);
                    quote!(&[#kind])
                }
                (false, Trait::Decode) => {
                    let kind = field_decode(field, index, site, path);
                    quote!(&[#kind])
                }
            }
        })
        .collect()
}

/// The checks on a splicing struct's built layout, the layout, its kinds in declaration order, and
/// whether its count decides its omissible fields.
struct Built {
    checks: TokenStream,
    layout: TokenStream,
    kinds: TokenStream,
    counted: TokenStream,
}

/// The layout and kinds of `fields` in one direction. Each field of its own is omissible as its
/// struct's count decides: a counted struct omits its `skip_serializing_if` and `skip`ped fields,
/// any other its absent `Option`s at the end.
fn built(
    fields: &[Field],
    (direction, which, path): (&TokenStream, Trait, &TokenStream),
    (kind, kinds): (TokenStream, Vec<TokenStream>),
) -> Built {
    let form = quote!(<Self as __p::ArrayForm<#direction>>);
    let counted = quote!(#form::COUNTED);
    let runs = fields.iter().scan(0usize, |own, field| {
        let member = &field.member;
        Some(if flattened(field) {
            let layout = child_layout(field, which, path);
            quote!(__p::Run::Flattened(#layout, ::core::mem::offset_of!(Self, #member)))
        } else {
            let index = Literal::usize_unsuffixed(*own);
            *own += 1;
            let when_counted = field.counted || matches!(field.key, Key::Skipped);
            let otherwise = field.omit_if_absent;
            quote!(__p::Run::Own(__p::field(LAYOUT_KEYS, #index, ::core::mem::offset_of!(Self, #member), if #counted { #when_counted } else { #otherwise })))
        })
    });
    let entries = quote!(__p::entries::<#form::Entries<__p::FieldLayout>>(0, &[#(#runs),*]));
    let children = fields.iter().filter(|field| flattened(field)).map(|field| {
        let ty = field.ty.to_token_stream();
        let layout = child_layout(field, which, path);
        quote!(assert!(
            !#counted || <#ty as __p::ArrayForm<#direction>>::COUNTED || !__p::holds_omissible(#layout),
            "cbor-static: a struct whose element count decides its omissible fields flattens one whose `Option`s are null or truncated instead"
        );
        assert!(
            !<#ty as __p::ArrayForm<#direction>>::SKIPS,
            "cbor-static: a flattened struct takes no `skip`ped field, which would sit among its parent's elements"
        );)
    });
    Built {
        checks: quote! {
            assert!(layout.fields.len() <= 64, "cbor-static: a struct has at most 64 fields, those of its flattened fields included");
            #(#children)*
        },
        layout: quote!(&const { __p::Layout { names: &[], fields: __p::as_slice(&const { #entries }) } }),
        kinds: quote!(__p::as_slice(&const { __p::gathered::<#kind, #form::Entries<#kind>>(&[#(#kinds),*]) })),
        counted,
    }
}
