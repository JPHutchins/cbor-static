//! Map-form structs with `flatten` fields, whose children's entries join the struct's own
//! map; their layout is built inside each impl. Each child's names, entries and kinds
//! are copied at compile time, at the field's place in declaration order, from the child's own
//! descriptors into arrays whose shapes `Flat` names, so the engine sees one map of at most 64
//! entries.

use proc_macro2::TokenStream;
use quote::quote;

use super::{Site, Trait};
use crate::model::{Directions, Field, Item, Mode, Unknown};

pub fn flattening(
    item: &Item,
    fields: &[Field],
    (unknown, mode): (Unknown, Mode),
    directions: Directions,
) -> TokenStream {
    use super::{
        Body, Only, admitted, codecs, fields_level, helpers, key, ordered, params, part_orders,
    };

    let own_keys = fields
        .iter()
        .filter(|field| !flattened(field))
        .map(|field| key(&field.key));
    let params = params(item);
    let flats = flats(item, fields, directions);
    let site = Site::new(&item.ident, &params.named);
    let codecs = codecs(item, directions, |which| {
        let (stack, depth) = fields_level(fields, which);
        let Built {
            checks,
            layout,
            kinds,
        } = built(fields, site, which, mode);
        match which {
            Trait::Encode => {
                let admitted = admitted(mode, part_orders(fields));
                Body {
                    kind: quote!(&{
                        let __layout: &'static __p::Layout = #layout;
                        #checks
                        #admitted
                        __p::EncKind::Struct { ops: __p::encode_ops(__layout), layout: __layout, kinds: #kinds, field_ptr: ::core::option::Option::None }
                    }),
                    stack,
                    depth,
                    only: Only::Encode(ordered(mode)),
                    group: TokenStream::new(),
                }
            }
            Trait::Decode => {
                let deny = matches!(unknown, Unknown::Deny);
                Body {
                    kind: quote!(&{
                        let __layout: &'static __p::Layout = #layout;
                        let __kinds: &'static [&'static __p::DecKind] = #kinds;
                        #checks
                        __p::DecKind::Struct { ops: __p::flat_map_ops(__layout, __kinds, #deny), layout: __layout, kinds: __kinds, drop: __p::drop_fn::<Self>() }
                    }),
                    stack,
                    depth,
                    only: Only::Decode {
                        lead: quote!(__p::Lead::MAP),
                    },
                    group: TokenStream::new(),
                }
            }
        }
    });
    let helpers = helpers(item, fields, &params, directions);
    quote! {
        const __LAYOUT_KEYS: &[__p::Key] = &[#(#own_keys),*];
        const __LAYOUT_NAMES: [::core::primitive::u8; const { __p::names_len(__LAYOUT_KEYS) }] = const { __p::names(__LAYOUT_KEYS) };
        #flats
        #helpers
        #codecs
    }
}

/// The struct's `Flat` and `MapForm` impls in each direction it derives: the shapes of its entries
/// and names, its flattened fields' in their places.
fn flats(item: &Item, fields: &[Field], directions: Directions) -> TokenStream {
    use super::marker_impls;

    marker_impls(item, directions, |direction| {
        let entries = storage(fields, &quote!(__p::Flat<#direction>), &quote!(__CborX));
        let names = fields.iter().filter(|field| flattened(field)).fold(
            quote!([::core::primitive::u8; <[_]>::len(&__LAYOUT_NAMES)]),
            |names, field| {
                let ty = &field.ty;
                quote!(__p::Concat<#names, <#ty as __p::Flat<#direction>>::Names>)
            },
        );
        let flat = quote! {
            type Entries<__CborX: ::core::marker::Copy + 'static> = #entries;
            type Names = #names;
        };
        [(quote!(Flat), flat), (quote!(MapForm), TokenStream::new())]
    })
}

/// The checks on a struct's built layout, the layout, and its kinds in its order.
struct Built {
    checks: TokenStream,
    layout: TokenStream,
    kinds: TokenStream,
}

/// The layout and kinds of `fields` in the direction `which`: sorted in a key order other than
/// declaration order.
fn built(fields: &[Field], site: Site, which: Trait, mode: Mode) -> Built {
    use quote::ToTokens as _;

    let (direction, path, kind) = (which.marker(), which.path(), which.kind());
    let reference = quote!(&'static #kind);
    let flat = quote!(<Self as __p::Flat<#direction>>);
    let children = fields
        .iter()
        .filter(|field| flattened(field))
        .map(|field| entries_layout(field, which));
    let names = quote!(__p::gathered::<::core::primitive::u8, #flat::Names>(&[&__LAYOUT_NAMES #(, #children.names)*]));
    let runs = runs(
        fields,
        |field| entries_layout(field, which),
        |field| field.omitted_from_map().to_token_stream(),
    );
    let kinds = kind_runs(fields, site, which, |field| {
        let (ty, kinds) = (&field.ty, which.kinds(&field.ty));
        quote!(__p::Choice::kinds(<#ty as #path>::CHOICE, #kinds))
    });
    let entries = quote!(__p::entries::<#flat::Entries<__p::FieldLayout>>(<[_]>::len(&__LAYOUT_NAMES), &[#(#runs),*]));
    let kinds = quote!(__p::gathered::<#reference, #flat::Entries<#reference>>(&[#(#kinds),*]));
    let (entries, kinds) = match mode {
        Mode::Declared => (entries, kinds),
        Mode::Bytewise | Mode::LengthFirst => {
            let length_first = mode == Mode::LengthFirst;
            let order = quote!(__p::sorted::<#flat::Entries<::core::primitive::u8>>(__p::as_slice(&#names), __p::as_slice(&#entries), #length_first));
            (
                quote!(__p::permuted(#entries, __p::as_slice(&#order))),
                quote!(__p::permuted(#kinds, __p::as_slice(&#order))),
            )
        }
    };
    Built {
        checks: quote! {
            ::core::assert!(__layout.fields.len() <= 64, "cbor-static: a struct has at most 64 entries, those of its flattened fields included");
            ::core::assert!(__p::distinct(__layout), "cbor-static: a flattened field's key is also another entry's");
        },
        layout: quote!(&const { __p::Layout { names: __p::as_slice(&const { #names }), fields: __p::as_slice(&const { #entries }) } }),
        kinds: quote!(__p::as_slice(&const { #kinds })),
    }
}

/// Each field's run of layout entries: a flattened field's `child` layout, or its own entry,
/// omitted when absent as `omissible` says.
pub fn runs(
    fields: &[Field],
    child: impl Fn(&Field) -> TokenStream,
    omissible: impl Fn(&Field) -> TokenStream,
) -> Vec<TokenStream> {
    use proc_macro2::Literal;

    fields
        .iter()
        .scan(0usize, |own, field| {
            let member = &field.member;
            Some(if flattened(field) {
                let layout = child(field);
                quote!(__p::Run::Flattened(#layout, ::core::mem::offset_of!(Self, #member)))
            } else {
                let index = Literal::usize_unsuffixed(*own);
                *own += 1;
                let omissible = omissible(field);
                quote!(__p::Run::Own(__p::field(
                    __LAYOUT_KEYS,
                    #index,
                    ::core::mem::offset_of!(Self, #member),
                    #omissible
                )))
            })
        })
        .collect()
}

/// Each field's run of kinds in the direction `which`: a flattened field's `child` ones, or its own.
pub fn kind_runs(
    fields: &[Field],
    site: Site,
    which: Trait,
    child: impl Fn(&Field) -> TokenStream,
) -> Vec<TokenStream> {
    use super::field_kinds;

    fields
        .iter()
        .zip(field_kinds(fields, site, which))
        .map(|(field, own)| {
            if flattened(field) {
                child(field)
            } else {
                quote!(&[#own])
            }
        })
        .collect()
}

/// The type of one value per entry of `fields`, in declaration order, each flattened field's
/// entries, as its type's `form` names them, in its place.
pub fn storage(fields: &[Field], form: &TokenStream, element: &TokenStream) -> TokenStream {
    fields
        .iter()
        .rev()
        .fold(quote!([#element; 0]), |rest, field| {
            let ty = &field.ty;
            if flattened(field) {
                quote!(__p::Concat<<#ty as #form>::Entries<#element>, #rest>)
            } else {
                quote!(__p::Concat<[#element; 1], #rest>)
            }
        })
}

/// A flattened field's layout, from its type's descriptor in the direction `which`.
pub fn child_layout(field: &Field, which: Trait) -> TokenStream {
    let layout = which.layout(&field.ty);
    quote!(__p::flattened(#layout))
}

/// A flattened field's entries' layout, from its type's descriptor in the direction `which`: a
/// keyed enum's choice, else its struct's.
fn entries_layout(field: &Field, which: Trait) -> TokenStream {
    let (ty, path, layout) = (&field.ty, which.path(), which.layout(&field.ty));
    quote!(__p::Choice::layout(<#ty as #path>::CHOICE, #layout))
}

/// Whether a field brings its type's entries into its struct's map.
pub fn flattened(field: &Field) -> bool {
    use crate::model::Key;

    matches!(field.key, Key::Flattened)
}
