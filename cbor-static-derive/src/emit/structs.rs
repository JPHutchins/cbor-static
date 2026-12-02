//! Structs as maps keyed by text, integer or `keys = Label` (D-09), or as positional arrays.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::Ident;

use super::claims::{self, Claims, Encoded};
use super::headed::{Leads, decode_layout, group};
use super::splice::array_forms;
use super::{
    Body, Order, Params, Placed, Site, Trait, admitted, arranged, derives, field_child,
    field_decode, field_encode, field_kind, field_stack, generic, helpers, impls, joined, key,
    layout, level, ordered, params, part_order, static_type, via, withs,
};
use crate::Directions;
use crate::model::{Field, Item, Key, Mode, StructForm, Unknown};

pub fn structure(
    item: &Item,
    fields: &[Field],
    (form, mode): (StructForm, Mode),
    directions: Directions,
) -> TokenStream {
    let name = format_ident!("LAYOUT");
    let sort = match form {
        StructForm::Map { .. } => mode,
        StructForm::Array | StructForm::Sequence => Mode::Declared,
    };
    let Placed {
        consts: layout_consts,
        reference: layout,
        fields: placed,
    } = placed(item, fields, (&name, sort));
    let Forms {
        encode: encode_ops,
        decode: decode_ops,
        lead,
    } = forms(form, fields.iter().any(|field| field.counted), &layout);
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
    let encode = impls(item, directions, Trait::Encode, |path| {
        let (stack, depth) = level(
            fields
                .iter()
                .map(|field| field_stack(field, Trait::Encode, path)),
        );
        let kinds = arranged(
            &name,
            sort,
            fields.iter().map(|field| field_encode(field, site, path)),
        );
        let parts = fields
            .iter()
            .filter_map(|field| Some((member_name(field), part_order(field, path)?)));
        let checks = admitted(mode, parts.clone());
        Body {
            group: group(form, fields, &placed, (Trait::Encode, path)),
            kind: quote!(&{ #checks #claims_prelude __p::EncKind::Struct { ops: #claimed_ops, layout: #claimed_layout, kinds: #kinds, field_ptr: None } }),
            stack,
            depth,
            lead: lead.clone(),
            order: match form {
                StructForm::Map { .. } => ordered(mode),
                StructForm::Array | StructForm::Sequence => {
                    joined(mode, parts.map(|(_, part)| part))
                }
            },
        }
    });
    let decode = impls(item, directions, Trait::Decode, |path| {
        let (stack, depth) = level(
            fields
                .iter()
                .map(|field| field_stack(field, Trait::Decode, path)),
        );
        let kinds = arranged(
            &name,
            sort,
            fields
                .iter()
                .enumerate()
                .map(|(index, field)| field_decode(field, index, site, path)),
        );
        let Leads { prelude, layout } = decode_layout(form, fields, (&layout, &placed), path);
        Body {
            group: group(form, fields, &placed, (Trait::Decode, path)),
            kind: quote!(&{ #prelude __p::DecKind::Struct { ops: #decode_ops, layout: #layout, kinds: #kinds, drop: __p::drop_fn::<Self>() } }),
            stack,
            depth,
            lead,
            order: Order::default(),
        }
    });
    let forms = form_impls(item, fields, form, directions);
    let helpers = helpers(item, fields, &params, directions);
    quote! {
        #layout_consts
        #forms
        #helpers
        #encode
        #decode
    }
}

/// The struct's layout named `name`, its fields in `sort` order: placed in the struct itself when
/// it is generic, else in its `'static` self.
fn placed(item: &Item, fields: &[Field], (name, sort): (&Ident, Mode)) -> Placed {
    let inline = generic(item);
    let placed_in = if inline {
        quote!(Self)
    } else {
        static_type(item)
    };
    layout(
        name,
        fields.iter().map(|field| {
            let member = &field.member;
            (
                key(&field.key),
                quote!(::core::mem::offset_of!(#placed_in, #member)),
                field.omit_if_absent,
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
    let labels = labels(fields);
    let map_form = map_forms(item, fields, form, directions);
    let array_form = (form == StructForm::Array).then(|| array_forms(item, fields, directions));
    quote!(#labels #map_form #array_form)
}

/// A unit struct, as `()`, or a newtype or `transparent` struct, as its `field` (D-08): the wrapped
/// type's descriptor, behind a const assert that the struct is laid out as that type. A decoded
/// value drops as the wrapper, which may have its own `Drop`. It commits to its field's key order,
/// or in `mode`, to that one, which makes it a deterministic root of the field.
pub fn transparent(
    item: &Item,
    field: Option<&Field>,
    mode: Mode,
    directions: Directions,
) -> TokenStream {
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
    let (bytes, _) = coding;
    let with = field.is_some_and(|field| field.with_module.is_some());
    let params = params(item);
    let site = Site::new(&item.ident, &params.named);
    let via = |which| field.and_then(|field| via(field, site, which));
    let wraps = quote!(assert!(
        __p::wraps::<Self, #ty>(#offset),
        "cbor-static: a unit or newtype struct must be laid out as what it wraps"
    ););
    let encode = impls(item, directions, Trait::Encode, |path| {
        let (stack, depth) = field_child(&ty, (bytes, with), (Trait::Encode, path));
        let kind = field_kind(
            &ty,
            coding,
            via(Trait::Encode).as_ref(),
            Trait::Encode,
            path,
        );
        let part = field.and_then(|field| part_order(field, path));
        let checks = admitted(
            mode,
            field
                .zip(part.clone())
                .map(|(field, part)| (member_name(field), part))
                .into_iter(),
        );
        Body {
            group: TokenStream::new(),
            kind: quote!({ #wraps #checks #kind }),
            stack,
            depth,
            lead: TokenStream::new(),
            order: joined(mode, part.into_iter()),
        }
    });
    let decode = impls(item, directions, Trait::Decode, |path| {
        let (stack, depth) = field_child(&ty, (bytes, with), (Trait::Decode, path));
        let kind = field_kind(
            &ty,
            coding,
            via(Trait::Decode).as_ref(),
            Trait::Decode,
            path,
        );
        Body {
            group: TokenStream::new(),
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
            lead: match (bytes, with) {
                (_, true) => quote!(__p::Lead::ANY),
                (true, false) => quote!(__p::Lead::BYTES),
                (false, false) => quote!(<#ty as #path>::LEAD),
            },
            order: Order::default(),
        }
    });
    let withs = withs(
        item,
        &item.ident,
        field.map_or_default(core::slice::from_ref),
        directions,
    );
    quote! {
        #withs
        #encode
        #decode
    }
}

/// A map-form struct's `MapForm` and `Flat` impls in each direction it derives.
fn map_forms(
    item: &Item,
    fields: &[Field],
    form: StructForm,
    directions: Directions,
) -> TokenStream {
    let Params {
        declared,
        named,
        bounds,
        ..
    } = params(item);
    let ident = &item.ident;
    let count = fields.len();
    [
        (Trait::Encode, quote!(__p::Encoding)),
        (Trait::Decode, quote!(__p::Decoding)),
    ]
    .into_iter()
    .filter(|(which, _)| matches!(form, StructForm::Map { .. }) && derives(directions, *which))
    .map(|(_, direction)| {
        quote! {
            impl #declared __p::MapForm<#direction> for #ident #named #bounds {}
            impl #declared __p::Flat<#direction> for #ident #named #bounds {
                type Entries<__CborX: Copy + 'static> = [__CborX; #count];
                type Names = [u8; LAYOUT_NAMES.len()];
            }
        }
    })
    .collect()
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
    quote!(assert!(
        __p::holds_written(#layout),
        "cbor-static: a `sequence` struct needs a field it always writes, or its encoding may be empty"
    );)
}

/// For `keys = Label`, a match over `Label` that names each field's variant once: a variant
/// without a field is E0004, and a field without a variant E0599 (D-09).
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

/// A field's name, for a diagnostic.
fn member_name(field: &Field) -> String {
    field.member.to_token_stream().to_string()
}
