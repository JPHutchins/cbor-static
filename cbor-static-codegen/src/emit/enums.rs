use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;

use super::choice;
use super::claims::Claims;
use super::shadows::{Placement, Shadow, owner};
use super::{Body, Only, Placed, Trait, forms, layout, params};
use crate::model::{Directions, EnumForm, Field, Item, Mode, Offsets, Payload, Repr, Variant};

/// An enum, as the impls and types the derive writes for it read it.
struct Enum<'a> {
    item: &'a Item,
    variants: &'a [Variant],
    form: &'a EnumForm,
    /// The `repr` it is written with, which types its discriminants.
    written: Repr,
    /// The `repr` its tables are laid out by, if it has them.
    repr: Repr,
    mode: Mode,
    shadows: Vec<Option<Shadow>>,
    /// Its parameters as its types name them.
    named: &'a TokenStream,
}

pub fn enumeration(
    item: &Item,
    variants: &[Variant],
    (written, offsets, mode): (Repr, Offsets, Mode),
    form: &EnumForm,
    directions: Directions,
) -> TokenStream {
    use super::shadows::{mirror, mirrored, shadow};
    use super::{codecs, generic};

    let ident = &item.ident;
    let params = params(item);
    let repr = written.of_tables(variants);
    let inline = generic(item);
    let placed_in = if inline {
        params.named.clone()
    } else {
        item.lifetime().map_or_default(|_| quote!(<'static>))
    };
    let enumerated = Enum {
        item,
        variants,
        form,
        written,
        repr,
        mode,
        shadows: variants
            .iter()
            .map(|variant| shadow(ident, variant, repr, &params))
            .collect(),
        named: &params.named,
    };
    let mirror_check = (repr == Repr::CU8).then(|| mirrored(ident, &placed_in));
    let mirror_definition = (repr == Repr::CU8).then(|| {
        let definition = mirror(ident, &enumerated.shadows, &params);
        let check = (!inline).then(|| quote!(const _: () = { #mirror_check };));
        quote!(#definition #check)
    });
    let placement = Placement {
        ident,
        statics: &placed_in,
        repr,
        offsets,
    };
    let layouts = Layouts {
        own: enumerated.own_layout(&placement, inline),
        payloads: enumerated.payload_layouts(&placement, inline),
        checks: mirror_check.filter(|_| inline).unwrap_or_default(),
    };
    let definitions = enumerated.shadows.iter().flatten().map(|s| &s.definition);
    let payload_consts = layouts
        .payloads
        .iter()
        .flatten()
        .map(|placed| &placed.consts);
    let enum_consts = &layouts.own.consts;
    let glue =
        (repr == Repr::Rust).then(|| glue(item, variants, &enumerated.shadows, (directions, mode)));
    let codecs = codecs(item, directions, |which| match which {
        Trait::Encode => enumerated.encode(
            &layouts,
            &Claims::of(item, directions, &quote!(::cbor_static::Decode<'static>)),
        ),
        Trait::Decode => enumerated.decode(&layouts),
    });
    let withs = payload_withs(item, variants, directions);
    let flats = choice::flats(item, form, variants, directions);
    quote! {
        #(#definitions)*
        #mirror_definition
        #enum_consts
        #(#payload_consts)*
        #glue
        #withs
        #flats
        #codecs
    }
}

/// The types of their own the derive emits for each variant's `with` fields, which their variant
/// owns.
fn payload_withs(item: &Item, variants: &[Variant], directions: Directions) -> TokenStream {
    use super::withs;

    variants
        .iter()
        .map(|variant| {
            withs(
                item,
                &owner(&item.ident, variant),
                variant.payload.fields(),
                directions,
            )
        })
        .collect()
}

/// Where an enum's impls find its layouts: its own, its struct variants', and the checks a layout
/// built in the impl needs there.
struct Layouts {
    own: Placed,
    payloads: Vec<Option<Placed>>,
    checks: TokenStream,
}

/// The glue a Rust-repr enum's encoding (`EnumGlue`) and decoding (`Assemble`) go through, each with
/// the direction that uses it. A struct variant's fields are asked for by their place in its layout,
/// which in a key order other than declaration order is the sorted one.
fn glue(
    item: &Item,
    variants: &[Variant],
    shadows: &[Option<Shadow>],
    (directions, mode): (Directions, Mode),
) -> TokenStream {
    use super::shadows::shadowed;
    use super::{Params, derives, sorted};

    let ident = &item.ident;
    let Params {
        declared,
        named,
        bounds,
        ..
    } = params(item);
    let indices = variants.iter().enumerate().map(|(index, variant)| {
        let index = Literal::u8_unsuffixed(u8::try_from(index).unwrap_or(u8::MAX));
        let name = &variant.ident;
        match &variant.payload {
            Payload::Unit => quote!(Self::#name => #index),
            Payload::Newtype(_) => quote!(Self::#name(..) => #index),
            Payload::Struct(_) | Payload::Positional(_) => quote!(Self::#name { .. } => #index),
        }
    });
    let pointers = variants.iter().flat_map(|variant| {
        let name = &variant.ident;
        match &variant.payload {
            Payload::Unit => vec![],
            Payload::Newtype(_) => vec![quote!((Self::#name(__value @ _), 0) => ::core::ptr::from_ref(__value).cast())],
            Payload::Struct(fields) | Payload::Positional(fields) => fields
                .iter()
                .enumerate()
                .map(|(index, Field { member, .. })| {
                    let index = Literal::u8_unsuffixed(u8::try_from(index).unwrap_or(u8::MAX));
                    match fields_order(&variant.payload, mode) {
                        Mode::Declared => quote!((Self::#name { #member: __value @ _, .. }, #index) => ::core::ptr::from_ref(__value).cast()),
                        Mode::Bytewise | Mode::LengthFirst => {
                            let order = sorted(&layout_ident(name));
                            quote!((Self::#name { #member: __value @ _, .. }, __field) if <[_]>::get(&#order, <::core::primitive::usize as ::core::convert::From<_>>::from(__field)) == ::core::option::Option::Some(&#index) => ::core::ptr::from_ref(__value).cast())
                        }
                    }
                })
                .collect(),
        }
    });
    let assembles = variants
        .iter()
        .zip(shadows)
        .enumerate()
        .map(|(index, (variant, shadow))| {
            let index = Literal::u8_unsuffixed(u8::try_from(index).unwrap_or(u8::MAX));
            let name = &variant.ident;
            let (shadow_ty, build) = match (&variant.payload, shadow) {
                (Payload::Newtype(_), Some(s)) => (s.ty.clone(), quote!(Self::#name(__shadow))),
                (Payload::Struct(fields) | Payload::Positional(fields), Some(s)) => {
                    let moves = fields.iter().map(|Field { member, .. }| {
                        let in_shadow = shadowed(member);
                        quote!(#member: __shadow.#in_shadow)
                    });
                    (s.ty.clone(), quote!(Self::#name { #(#moves),* }))
                }
                _ => (quote!(()), quote!({ let () = __shadow; Self::#name })),
            };
            quote! {
                #[automatically_derived]
                impl #declared __p::Assemble<#index> for #ident #named #bounds {
                    type Shadow = #shadow_ty;
                    fn assemble(__shadow: <Self as __p::Assemble<#index>>::Shadow) -> Self { #build }
                }
            }
        });
    let enum_glue = derives(directions, Trait::Encode).then(|| {
        quote! {
            #[automatically_derived]
            impl #declared __p::EnumGlue for #ident #named #bounds {
                fn variant_index(&self) -> ::core::primitive::u8 { match self { #(#indices),* } }
                fn field_ptr(&self, __field: ::core::primitive::u8) -> *const ::core::primitive::u8 {
                    match (self, __field) { #(#pointers,)* _ => ::core::ptr::null() }
                }
            }
        }
    });
    let assembles = derives(directions, Trait::Decode)
        .then_some(assembles)
        .into_iter()
        .flatten();
    quote! {
        #enum_glue
        #(#assembles)*
    }
}

impl Enum<'_> {
    fn encode(&self, layouts: &Layouts, claims: &Claims) -> Body {
        use super::claims::{self, Encoded};
        use super::{admitted, joined, ordered, part_orders};

        let Self {
            variants,
            form,
            repr,
            mode,
            ..
        } = *self;
        let (index, field_ptr) = if repr == Repr::Rust {
            (
                quote!(__p::index_of::<Self>),
                quote!(::core::option::Option::Some(__p::field_ptr_of::<Self>)),
            )
        } else {
            (quote!(__p::index_tag), quote!(::core::option::Option::None))
        };
        let payloads = self.payloads(layouts, Trait::Encode, &quote!(field_ptr: #field_ptr));
        let (stack, depth) = stack(variants, Trait::Encode, false);
        let parts = variants.iter().flat_map(|variant| {
            part_orders(variant.payload.fields()).map(|(member, part)| {
                let name = match &variant.payload {
                    Payload::Newtype(_) => variant.ident.to_string(),
                    Payload::Unit | Payload::Struct(_) | Payload::Positional(_) => {
                        format!("{variant}::{member}", variant = variant.ident)
                    }
                };
                (name, part)
            })
        });
        let Encoded {
            prelude,
            ops,
            layout,
        } = claims::untagged(
            form,
            variants,
            claims,
            (
                &forms::ops(form, spliced(form, variants), Trait::Encode),
                &layouts.own.reference,
            ),
        );
        let admitted = admitted(mode, parts.clone());
        let mirrored = &layouts.checks;
        let checks = quote!(#admitted #mirrored #prelude);
        let kind = quote!(__p::EncKind::Enum { ops: #ops, layout: #layout, payloads: &[#(#payloads),*], index: #index, field_ptr: #field_ptr });
        let writes_a_map = matches!(form, EnumForm::Internal { .. } | EnumForm::Adjacent { .. })
            || variants
                .iter()
                .any(|variant| matches!(variant.payload, Payload::Struct(_)));
        Body {
            group: choice::choice(form, variants, &layouts.own, Trait::Encode),
            kind: if checks.is_empty() {
                quote!(&#kind)
            } else {
                quote!(&{ #checks #kind })
            },
            stack,
            depth,
            only: Only::Encode(if writes_a_map {
                ordered(mode)
            } else {
                joined(mode, parts)
            }),
        }
    }

    fn decode(&self, layouts: &Layouts) -> Body {
        let Self {
            variants,
            form,
            repr,
            ..
        } = *self;
        let payloads = self.payloads(
            layouts,
            Trait::Decode,
            &quote!(drop: ::core::option::Option::None),
        );
        let entries = payloads.iter().enumerate().map(|(index, payload)| {
            let index = Literal::u8_unsuffixed(u8::try_from(index).unwrap_or(u8::MAX));
            let assemble = match repr {
                Repr::Rust => quote!(__p::assemble::<Self, #index>),
                Repr::U8 | Repr::CU8 => quote!(__p::write_tag::<#index>),
            };
            quote!(__p::DecVariant { payload: #payload, assemble: #assemble })
        });
        let fits = self
            .shadows
            .iter()
            .flatten()
            .filter(|_| repr == Repr::Rust)
            .map(|s| {
                let shadow = &s.ty;
                quote! {
                    ::core::assert!(
                        ::core::mem::size_of::<#shadow>() <= ::core::mem::size_of::<Self>()
                            && ::core::mem::align_of::<#shadow>()
                                <= ::core::mem::align_of::<Self>(),
                        "cbor-static: a variant payload does not fit its enum; add #[repr(C, u8)]",
                    );
                }
            });
        let (stack, depth) = stack(variants, Trait::Decode, unit_payload_frames(form));
        let path = Trait::Decode.path();
        let forms::Walked {
            prelude,
            ops,
            layout,
        } = forms::decode_walk(
            form,
            (variants, &payloads),
            &path,
            (
                &forms::ops(form, spliced(form, variants), Trait::Decode),
                &layouts.own,
            ),
        );
        let checks = &layouts.checks;
        Body {
            group: choice::choice(form, variants, &layouts.own, Trait::Decode),
            kind: quote!(&{
                #(#fits)*
                #checks
                #prelude
                __p::DecKind::Enum { ops: #ops, layout: #layout, variants: &[#(#entries),*], drop: __p::drop_fn::<Self>() }
            }),
            stack,
            depth,
            only: Only::Decode {
                lead: forms::lead(form, variants, &path),
            },
        }
    }

    /// The enum's own layout: an entry per variant, at its payload's offset if it is a newtype's in a
    /// primitive `repr`, then its form's others.
    fn own_layout(&self, placement: &Placement, inline: bool) -> Placed {
        layout(
            &format_ident!("__LAYOUT"),
            self.variants
                .iter()
                .zip(&self.shadows)
                .zip(forms::variant_keys(
                    self.form,
                    (self.variants, self.written),
                ))
                .map(|((variant, shadow), key)| {
                    let offset = match (&variant.payload, shadow) {
                        (Payload::Newtype(_), Some(s)) if self.repr != Repr::Rust => {
                            placement.offset(&variant.ident, &s.ident, None)
                        }
                        _ => quote!(0),
                    };
                    (
                        key,
                        offset,
                        spliced(self.form, core::slice::from_ref(variant)),
                    )
                })
                .chain(
                    forms::extras(self.form)
                        .into_iter()
                        .map(|key| (key, quote!(0), false)),
                ),
            Mode::Declared,
            inline,
        )
    }

    /// Each struct or positional variant's layout, its fields placed in its shadow, a struct
    /// variant's sorted in the enum's key order.
    fn payload_layouts(&self, placement: &Placement, inline: bool) -> Vec<Option<Placed>> {
        use super::key;
        use crate::model::omitted;

        self.variants
            .iter()
            .zip(&self.shadows)
            .map(|(variant, shadow)| match (&variant.payload, shadow) {
                (Payload::Struct(fields) | Payload::Positional(fields), Some(s)) => Some(layout(
                    &layout_ident(&variant.ident),
                    fields
                        .iter()
                        .zip(omitted(
                            fields,
                            matches!(variant.payload, Payload::Positional(_)),
                        ))
                        .map(|(field, omitted)| {
                            (
                                key(&field.key),
                                placement.offset(&variant.ident, &s.ident, Some(&field.member)),
                                omitted,
                            )
                        }),
                    fields_order(&variant.payload, self.mode),
                    inline,
                )),
                _ => None,
            })
            .collect()
    }

    /// Each variant's payload descriptor in the direction `which`, if it has one, a struct's ending
    /// in `last`.
    fn payloads(&self, layouts: &Layouts, which: Trait, last: &TokenStream) -> Vec<TokenStream> {
        use super::{Site, arranged, field_kind, field_kinds, via};

        self.variants
            .iter()
            .zip(&layouts.payloads)
            .map(|(variant, placed)| {
                let owner = owner(&self.item.ident, variant);
                let site = Site::new(&owner, self.named);
                let described = |fields: &[Field], layout: &TokenStream, ops: TokenStream| {
                    let kind = which.kind();
                    let kinds = arranged(
                        &layout_ident(&variant.ident),
                        fields_order(&variant.payload, self.mode),
                        &field_kinds(fields, site, which),
                    );
                    quote!(::core::option::Option::Some(&#kind::Struct {
                        ops: #ops,
                        layout: #layout,
                        kinds: #kinds,
                        #last
                    }))
                };
                match (&variant.payload, placed) {
                    (Payload::Newtype(field), _) => {
                        let check = forms::newtype_check(self.form, &field.ty, which);
                        let kind = field_kind(
                            &field.ty,
                            field.coding(),
                            via(field, site, which).as_ref(),
                            which,
                        );
                        quote!(::core::option::Option::Some({ #check #kind }))
                    }
                    (Payload::Struct(fields), Some(Placed { reference, .. })) => {
                        described(fields, reference, map_ops(reference, which))
                    }
                    (Payload::Positional(fields), Some(Placed { reference, .. })) => {
                        described(fields, reference, self.positional_ops(fields, which))
                    }
                    (Payload::Unit, _) | (Payload::Struct(_) | Payload::Positional(_), None) => {
                        quote!(::core::option::Option::None)
                    }
                }
            })
            .collect()
    }

    fn positional_ops(&self, fields: &[Field], which: Trait) -> TokenStream {
        match (
            which,
            spliced(self.form, self.variants),
            fields.iter().any(Field::counted),
        ) {
            (Trait::Encode, true, false) => quote!(&__p::ENCODE_INDEXED),
            (Trait::Encode, true, true) => quote!(&__p::ENCODE_INDEXED_COUNTED),
            (Trait::Encode, false, false) => quote!(&__p::ENCODE_ARRAY),
            (Trait::Encode, false, true) => quote!(&__p::ENCODE_COUNTED),
            (Trait::Decode, _, true) => quote!(&__p::DECODE_COUNTED),
            (Trait::Decode, _, false) => quote!(&__p::DECODE_ARRAY),
        }
    }
}

fn map_ops(layout: &TokenStream, which: Trait) -> TokenStream {
    match which {
        Trait::Encode => quote!(&__p::ENCODE_MAP),
        Trait::Decode => quote!(__p::map_ops(#layout, false)),
    }
}

/// One level per enum frame, over each variant's payload. A unit variant has none, unless
/// `unit_frames`: an internally tagged unit variant decodes through an empty payload map.
fn stack(variants: &[Variant], which: Trait, unit_frames: bool) -> (TokenStream, TokenStream) {
    use super::{field_child, fields_level, level};

    level(variants.iter().map(|variant| match &variant.payload {
        Payload::Unit if unit_frames => level(core::iter::empty()),
        Payload::Unit => (quote!(()), quote!(0)),
        Payload::Newtype(field) => {
            field_child(&field.ty, (field.bytes, field.with_module.is_some()), which)
        }
        Payload::Struct(fields) | Payload::Positional(fields) => fields_level(fields, which),
    }))
}

const fn fields_order(payload: &Payload, mode: Mode) -> Mode {
    match payload {
        Payload::Positional(_) => Mode::Declared,
        Payload::Unit | Payload::Newtype(_) | Payload::Struct(_) => mode,
    }
}

fn spliced(form: &EnumForm, variants: &[Variant]) -> bool {
    matches!(form, EnumForm::Index)
        && variants
            .iter()
            .any(|variant| matches!(variant.payload, Payload::Positional(_)))
}

const fn unit_payload_frames(form: &EnumForm) -> bool {
    matches!(form, EnumForm::Internal { .. })
}

fn layout_ident(variant: &Ident) -> Ident {
    format_ident!("__{variant}_LAYOUT", variant = variant)
}
