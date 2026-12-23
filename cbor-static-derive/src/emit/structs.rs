//! Structs as maps keyed by text, integer or `keys = Label`, or as positional arrays, and as what
//! they wrap: each one's description, which the library builds its descriptors from.

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned as _;

use super::coded::{
    Container, described, keys, names_ident, places_ident, stack, stack_of, starts,
};
use super::{
    Impl, Site, Trait, codec_generics, derives, generic, helpers, impls, key, params, static_type,
};
use crate::Directions;
use crate::model::{Field, Item, Key, Mode, StructForm, Unknown};

pub fn structure(
    item: &Item,
    fields: &[Field],
    (form, mode): (StructForm, Mode),
    directions: Directions,
) -> TokenStream {
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let count = Literal::usize_unsuffixed(fields.len());
    let headed = form == StructForm::Sequence && fields.iter().any(|field| field.counted);
    let label = |field: &Field| field.member.to_token_stream().to_string();
    let codec = |which| {
        let container = Container {
            which,
            site,
            map: matches!(form, StructForm::Map { .. }),
        };
        let leads = match which {
            Trait::Decode if headed => Some(quote!(__d::LeadNames::of::<'de, Self, #count>())),
            Trait::Encode if headed && directions == Directions::Both && !generic(item) => {
                let decoder = static_type(item);
                Some(quote!(__d::LeadNames::of::<'static, #decoder, #count>()))
            }
            Trait::Encode | Trait::Decode => None,
        };
        let described = description(
            item,
            fields,
            &Described {
                variant: 0,
                form: &wire_form(form),
                name: "LAYOUT",
                mode,
                container,
                glue: match which {
                    Trait::Encode => quote!(None),
                    Trait::Decode => quote!(__p::drop_fn::<Self>()),
                },
                leads,
            },
            label,
            |field| {
                let member = &field.member;
                quote!(::core::mem::offset_of!(Self, #member))
            },
        );
        let started =
            (which == Trait::Decode && (headed || form == StructForm::Array)).then(|| {
                started(
                    item,
                    fields
                        .iter()
                        .enumerate()
                        .map(|(at, field)| starts(field, at, container)),
                )
            });
        let shaped = shaped(item, fields, form, container);
        let (walk, group) = match which {
            Trait::Encode => (
                quote!(__d::struct_encoding::<Self, 0>()),
                quote!(const GROUP_ENCODE: &'static __p::EncKind = {
                    __d::encodes_group::<Self>();
                    __d::group_encoding::<Self, #count>()
                };),
            ),
            Trait::Decode => (
                quote!(__d::struct_decoding::<'de, Self, 0>()),
                quote! {
                    const GROUP_DECODE: &'static __p::DecKind = {
                        __d::decodes_group::<'de, Self, #count>();
                        __d::group_decoding::<'de, Self, #count>()
                    };
                    const GROUP_LEAD: __p::Lead = __d::group_lead::<'de, Self, #count>();
                },
            ),
        };
        let codec = impls(
            item,
            which,
            &Impl {
                walk,
                facts: quote!(__d::struct_facts::<'de, Self, 0>()),
                stack: stack(fields, container),
                lead: match form {
                    StructForm::Map { .. } => quote!(__p::Lead::MAP),
                    StructForm::Array | StructForm::Sequence => quote!(__p::Lead::ARRAY),
                },
                mode,
                extras: (form == StructForm::Array)
                    .then_some(group)
                    .unwrap_or_default(),
            },
        );
        quote!(#described #started #shaped #codec)
    };
    let codecs = derived(directions).map(codec);
    let layout_keys = keys("LAYOUT", fields.iter().map(|field| key(&field.key)));
    let labels = labels(fields);
    let helpers = helpers(item, fields, &params, directions);
    quote!(#layout_keys #labels #helpers #(#codecs)*)
}

/// The directions `directions` derives.
pub fn derived(directions: Directions) -> impl Iterator<Item = Trait> {
    [Trait::Encode, Trait::Decode]
        .into_iter()
        .filter(move |which| derives(directions, *which))
}

/// What a `Described` impl says besides its fields.
pub struct Described<'a> {
    pub variant: u8,
    pub form: &'a TokenStream,
    /// The prefix of the consts that hold its keys.
    pub name: &'a str,
    pub mode: Mode,
    pub container: Container<'a>,
    pub glue: TokenStream,
    pub leads: Option<TokenStream>,
}

/// The `Described` impl of `fields`, each named by `label` in diagnostics and lying at `offset`.
pub fn description(
    item: &Item,
    fields: &[Field],
    Described {
        variant,
        form,
        name,
        mode,
        container,
        glue,
        leads,
    }: &Described,
    label: impl Fn(&Field) -> String,
    offset: impl Fn(&Field) -> TokenStream,
) -> TokenStream {
    let which = container.which;
    let direction = which.direction();
    let ident = &item.ident;
    let codec = codec_generics(item, which);
    let (generics, _, bounds) = codec.split_for_impl();
    let (_, named, _) = item.generics.split_for_impl();
    let index = Literal::u8_unsuffixed(*variant);
    let this = quote!(<Self as __d::Described<#direction, #index>>);
    let described = fields
        .iter()
        .enumerate()
        .map(|(at, field)| described(field, at, *container, (&label(field), &offset(field))));
    let (own, names) = (places_ident(name), names_ident(name));
    let all_names = if fields.iter().any(flattened) {
        let all_names = names_storage(fields, *container, &names);
        quote!(__p::as_slice(&const { __d::names_in::<_, _, #all_names>(&#names, #this::FIELDS) }))
    } else {
        quote!(&#names)
    };
    let of = |element: &TokenStream| storage(fields, *container, element);
    let (places, bytes, kinds) = (
        of(&quote!(__p::FieldLayout)),
        of(&quote!(u8)),
        of(&match which {
            Trait::Encode => quote!(&'static __p::EncKind),
            Trait::Decode => quote!(&'static __p::DecKind),
        }),
    );
    let order = order_of(*mode);
    let sorted = (*mode != Mode::Declared && container.map).then(|| {
        quote! {
            const SORTED: &'static [u8] = __p::as_slice(&const {
                __d::arrangement::<_, _, #bytes, #places>(#this::NAMES, (#names.len(), &#own), #this::FIELDS, #order)
            });
        }
    });
    let checked = match which {
        Trait::Encode => quote!(__d::encodes::<Self, #index>()),
        Trait::Decode => quote!(__d::decodes::<'de, Self, #index>()),
    };
    let leads = leads
        .as_ref()
        .map(|leads| quote!(const LEADS: Option<__d::LeadNames> = Some(#leads);));
    quote! {
        impl #generics __d::Described<#direction, #index> for #ident #named #bounds {
            const FORM: __d::Form = __d::Form::#form;
            const FIELDS: __d::FieldsOf<#direction> = &[#(#described),*];
            const NAMES: &'static [u8] = #all_names;
            const TABLE: __d::Table<<#direction as __d::Direction>::Kind> = __d::Table {
                layout: &const { __p::Layout {
                    names: #this::NAMES,
                    fields: __p::as_slice(&const { __d::places::<_, _, #places>((#names.len(), &#own), #this::FIELDS, #this::SORTED) }),
                } },
                kinds: __p::as_slice(&const { __d::kinds::<_, _, #kinds>(#this::FIELDS, #this::SORTED) }),
            };
            const ORDER: __p::Order = #order;
            const GLUE: <#direction as __d::Direction>::Glue = #glue;
            #sorted
            #leads
            const CHECKED: () = #checked;
        }
    }
}

/// The type of one `element` per entry of `fields`, each flattened field's in its place.
fn storage(fields: &[Field], container: Container, element: &TokenStream) -> TokenStream {
    if !fields.iter().any(flattened) {
        let count = Literal::usize_unsuffixed(fields.len());
        return quote!([#element; #count]);
    }
    let form = flat(container);
    fields
        .iter()
        .rev()
        .fold(quote!([#element; 0]), |rest, field| {
            let ty = &field.ty;
            if flattened(field) {
                quote_spanned!(ty.span()=> __p::Concat<<#ty as #form>::Entries<#element>, #rest>)
            } else {
                quote!(__p::Concat<[#element; 1], #rest>)
            }
        })
}

/// The type of `fields`' names: their own, then each flattened field's.
fn names_storage(fields: &[Field], container: Container, own: &syn::Ident) -> TokenStream {
    let form = flat(container);
    fields
        .iter()
        .filter(|field| container.map && flattened(field))
        .fold(quote!([u8; #own.len()]), |names, field| {
            let ty = &field.ty;
            quote_spanned!(ty.span()=> __p::Concat<#names, <#ty as #form>::Names>)
        })
}

fn flat(container: Container) -> TokenStream {
    let direction = container.which.direction();
    if container.map {
        quote!(__p::Flat<#direction>)
    } else {
        quote!(__p::ArrayForm<#direction>)
    }
}

/// The shapes a struct flattening this one copies its entries into.
fn shaped(item: &Item, fields: &[Field], form: StructForm, container: Container) -> TokenStream {
    let direction = container.which.direction();
    let ident = &item.ident;
    let codec = codec_generics(item, container.which);
    let (generics, _, bounds) = codec.split_for_impl();
    let (_, named, _) = item.generics.split_for_impl();
    let entries = storage(fields, container, &quote!(__CborX));
    match form {
        StructForm::Map { .. } => {
            let names = names_storage(fields, container, &names_ident("LAYOUT"));
            quote! {
                impl #generics __p::MapForm<#direction> for #ident #named #bounds {}
                impl #generics __p::Flat<#direction> for #ident #named #bounds {
                    type Entries<__CborX: Copy + 'static> = #entries;
                    type Names = #names;
                }
            }
        }
        StructForm::Array => quote! {
            impl #generics __p::ArrayForm<#direction> for #ident #named #bounds {
                type Entries<__CborX: Copy + 'static> = #entries;
            }
        },
        StructForm::Sequence => TokenStream::new(),
    }
}

/// The heads each of an item's fields or variants can start with.
pub fn started(item: &Item, heads: impl ExactSizeIterator<Item = TokenStream>) -> TokenStream {
    let ident = &item.ident;
    let codec = codec_generics(item, Trait::Decode);
    let (generics, _, bounds) = codec.split_for_impl();
    let (_, named, _) = item.generics.split_for_impl();
    let count = Literal::usize_unsuffixed(heads.len());
    quote! {
        impl #generics __d::Started<'de, #count> for #ident #named #bounds {
            const HEADS: [__p::Lead; #count] = [#(#heads),*];
        }
    }
}

fn wire_form(form: StructForm) -> TokenStream {
    match form {
        StructForm::Map { unknown } => {
            let deny = unknown == Unknown::Deny;
            quote!(Map { deny: #deny })
        }
        StructForm::Array => quote!(Array),
        StructForm::Sequence => quote!(Sequence),
    }
}

pub fn order_of(mode: Mode) -> TokenStream {
    match mode {
        Mode::Declared => quote!(__p::Order::Declared),
        Mode::Bytewise => quote!(__p::Order::Bytewise),
        Mode::LengthFirst => quote!(__p::Order::LengthFirst),
    }
}

/// A unit struct, as `()`, or a newtype or `transparent` struct, as its `field`.
pub fn transparent(
    item: &Item,
    field: Option<&Field>,
    mode: Mode,
    directions: Directions,
) -> TokenStream {
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let codecs = derived(directions).map(|which| {
        let container = Container {
            which,
            site,
            map: false,
        };
        let direction = which.direction();
        let (wrapped, described, stack, lead) = field.map_or_else(
            || {
                (
                    quote!(()),
                    quote!(__d::Field { name: "()", at: 0, omission: __d::Omission::Never, coding: <() as __d::Coded<#direction>>::CODING }),
                    quote!(<() as __d::Coded<#direction>>::Stack),
                    quote!(<() as __d::Starts<'de>>::LEAD),
                )
            },
            |field| {
                let member = &field.member;
                (
                    field.ty.to_token_stream(),
                    described(
                        field,
                        0,
                        container,
                        (&member.to_token_stream().to_string(), &quote!(::core::mem::offset_of!(Self, #member))),
                    ),
                    stack_of(field, 0, container),
                    starts(field, 0, container),
                )
            },
        );
        let (walk, checked) = match which {
            Trait::Encode => (
                quote!(__d::wrap_encoding::<Self>()),
                quote!(__d::encodes_wrapped::<Self>()),
            ),
            Trait::Decode => (
                quote!(__d::wrap_decoding::<'de, Self>()),
                quote!(__d::decodes_wrapped::<'de, Self>()),
            ),
        };
        let (ident, order) = (&item.ident, order_of(mode));
        let codec = codec_generics(item, which);
        let (generics, _, bounds) = codec.split_for_impl();
        let (_, named, _) = item.generics.split_for_impl();
        let codec = impls(
            item,
            which,
            &Impl {
                walk,
                facts: quote!(<Self as __d::Wraps<#direction>>::FIELD.coding.facts),
                stack,
                lead,
                mode,
                extras: TokenStream::new(),
            },
        );
        quote! {
            impl #generics __d::Wraps<#direction> for #ident #named #bounds {
                type Wrapped = #wrapped;
                const FIELD: __d::Field<<#direction as __d::Direction>::Kind, <#direction as __d::Direction>::Facts> = #described;
                const ORDER: __p::Order = #order;
                const CHECKED: () = #checked;
            }
            #codec
        }
    });
    let helpers = helpers(
        item,
        field.map_or_default(core::slice::from_ref),
        &params,
        directions,
    );
    quote!(#helpers #(#codecs)*)
}

/// For `keys = Label`, a match over `Label` that names each field's variant once: a variant
/// without a field is E0004, and a field without a variant E0599.
fn labels(fields: &[Field]) -> Option<TokenStream> {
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

/// Whether a field brings its type's entries into its struct's.
fn flattened(field: &Field) -> bool {
    matches!(field.key, Key::Flattened)
}
