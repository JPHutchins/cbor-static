//! Enums: each variant's description, which the library builds the descriptors from, and the glue
//! that only the type itself can give: how a variant is told, read and made.

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::Ident;

use super::coded::{
    Container, coding, keys, level, names_ident, places_ident, stack, stack_of, starts,
};
use super::shadows::{Placement, Shadow, mirror, mirrored, owner, shadow, shadowed};
use super::structs::{Described, derived, description, order_of, started};
use super::{
    Impl, Params, Site, Trait, choice, codec_generics, derives, generic, impls, key, params,
    static_type, text_key, withs,
};
use crate::Directions;
use crate::model::{EnumForm, Field, Item, Mode, Offsets, Payload, Repr, Variant};

pub fn enumeration(
    item: &Item,
    variants: &[Variant],
    (repr, offsets, mode): (Repr, Offsets, Mode),
    form: &EnumForm,
    directions: Directions,
) -> TokenStream {
    let ident = &item.ident;
    let params = params(item);
    let shadows: Vec<Option<Shadow>> = variants
        .iter()
        .map(|variant| shadow(ident, variant, repr, &params))
        .collect();
    let of = Enumeration {
        item,
        variants,
        shadows: &shadows,
        form,
        repr,
        mode,
        directions,
        placement: Placement {
            ident,
            statics: &params.named,
            repr,
            offsets,
        },
        params: &params,
    };
    let mirror = (repr == Repr::CU8).then(|| mirror(ident, &shadows, &params));
    let definitions = shadows.iter().flatten().map(|shadow| &shadow.definition);
    let keys = keys(
        "LAYOUT",
        variant_keys(form, variants).into_iter().chain(extras(form)),
    );
    let payload_keys = variants.iter().filter_map(|variant| {
        let fields = inline(&variant.payload)?;
        Some(super::coded::keys(
            &layout_name(&variant.ident),
            fields.iter().map(|field| key(&field.key)),
        ))
    });
    let glue = glue(&of);
    let withs: TokenStream = variants
        .iter()
        .map(|variant| {
            let fields = match &variant.payload {
                Payload::Unit => &[],
                Payload::Newtype(field) => core::slice::from_ref(field.as_ref()),
                Payload::Struct(fields) | Payload::Positional(fields) => fields.as_slice(),
            };
            withs(item, &owner(ident, variant), fields, directions)
        })
        .collect();
    let flats = choice::flats(item, form, variants, directions);
    let codecs = derived(directions).map(|which| of.codec(which));
    quote! {
        #(#definitions)*
        #mirror
        #keys
        #(#payload_keys)*
        #glue
        #withs
        #flats
        #(#codecs)*
    }
}

struct Enumeration<'a> {
    item: &'a Item,
    variants: &'a [Variant],
    shadows: &'a [Option<Shadow>],
    form: &'a EnumForm,
    repr: Repr,
    mode: Mode,
    directions: Directions,
    placement: Placement<'a>,
    params: &'a Params,
}

impl Enumeration<'_> {
    /// The enum's description in the direction `which`, its variants' and its codec trait's impl.
    fn codec(&self, which: Trait) -> TokenStream {
        let Self {
            item,
            variants,
            form,
            mode,
            ..
        } = self;
        let direction = which.direction();
        let ident = &item.ident;
        let codec = codec_generics(item, which);
        let (generics, _, bounds) = codec.split_for_impl();
        let named = &self.params.named;
        let count = Literal::usize_unsuffixed(variants.len());
        let entries = Literal::usize_unsuffixed(variants.len() + extras(form).len());
        let tagging = tagging(form);
        let order = order_of(*mode);
        let described = variants
            .iter()
            .enumerate()
            .map(|(at, variant)| self.variant(at, variant, which));
        let payloads = self.payloads(which);
        let (places, names) = (places_ident("LAYOUT"), names_ident("LAYOUT"));
        let this = quote!(<Self as __d::Enumerated<#direction, #count>>);
        let leads = self
            .leads(which)
            .map(|leads| quote!(const LEADS: Option<__d::LeadNames> = Some(#leads);));
        let walked = match (form, which) {
            (EnumForm::Untagged { by_keys: true }, Trait::Decode) => {
                Some(quote!(__d::led_by_keys::<'de, Self, #count, { (__p::Narrow::ENCODED_LEN + 1) * #count }, { (__p::Lead::WIDE_LEN + 1) * #count }>()))
            }
            (EnumForm::Untagged { .. }, _) => Some(quote!(__d::led(#this::LEADS, #this::LAYOUT))),
            _ => None,
        }
        .map(|walked| quote!(const WALKED: &'static __p::Layout = &const { #walked };));
        let mirrored = (self.repr == Repr::CU8).then(|| mirrored(ident, named));
        let (walk, checked, read) = match which {
            Trait::Encode => (
                quote!(__d::enum_encoding::<Self, #count>()),
                quote!(__d::encodes_enum::<Self, #count>()),
                self.indexed(),
            ),
            Trait::Decode => (
                quote!(__d::enum_decoding::<'de, Self, #count>()),
                quote!(__d::decodes_enum::<'de, Self, #count>()),
                self.assembled(),
            ),
        };
        let heads = (which == Trait::Decode)
            .then(|| started(item, variants.iter().map(|variant| self.head(variant))));
        let codec = impls(
            item,
            which,
            &Impl {
                walk,
                facts: quote!(__d::enum_facts::<'de, Self, #count>()),
                stack: self.stack(which),
                lead: quote!(__d::any_lead::<'de, Self, #count>()),
                mode: *mode,
                extras: choice::choice(form, variants, &quote!(#this::LAYOUT), which),
            },
        );
        quote! {
            #(#described)*
            impl #generics __d::Enumerated<#direction, #count> for #ident #named #bounds {
                const TAGGING: __d::Tagging = #tagging;
                const VARIANTS: &'static [__d::Variant<<#direction as __d::Direction>::Kind, <#direction as __d::Direction>::Facts>; #count] = &[#(#payloads),*];
                const LAYOUT: &'static __p::Layout = &const { __p::Layout {
                    names: &#names,
                    fields: &const { __d::variant_places::<_, _, #entries>(#tagging, #places, #this::VARIANTS) },
                } };
                const ORDER: __p::Order = #order;
                #leads
                #walked
                const CHECKED: () = { #mirrored #checked };
            }
            #read
            #heads
            #codec
        }
    }

    fn container<'a>(&'a self, owner: &'a Ident, which: Trait) -> Container<'a> {
        Container {
            which,
            site: Site::new(owner, &self.params.named),
            map: true,
        }
    }

    /// The leads an untagged enum's variants are told apart by, where `which` can name them.
    fn leads(&self, which: Trait) -> Option<TokenStream> {
        let count = Literal::usize_unsuffixed(self.variants.len());
        let by_keys = match self.form {
            EnumForm::Untagged { by_keys } => *by_keys,
            EnumForm::External
            | EnumForm::Index
            | EnumForm::CborTag
            | EnumForm::Internal { .. }
            | EnumForm::Adjacent { .. } => return None,
        };
        match which {
            Trait::Decode => Some(quote!(__d::LeadNames::of::<'de, Self, #count>())),
            Trait::Encode if self.directions != Directions::Both => None,
            Trait::Encode if by_keys => {
                let decoder = super::by_keys::decoder(self.item);
                Some(quote!(__d::LeadNames::of::<'static, #decoder, #count>()))
            }
            Trait::Encode if generic(self.item) => None,
            Trait::Encode => {
                let decoder = static_type(self.item);
                Some(quote!(__d::LeadNames::of::<'static, #decoder, #count>()))
            }
        }
    }

    /// The description of a struct or positional `variant`'s fields, placed in its shadow.
    fn variant(&self, at: usize, variant: &Variant, which: Trait) -> TokenStream {
        let Some(fields) = inline(&variant.payload) else {
            return TokenStream::new();
        };
        let Some(shadow) = &self.shadows[at] else {
            return TokenStream::new();
        };
        let positional = matches!(variant.payload, Payload::Positional(_));
        let owner = owner(&self.item.ident, variant);
        let glue = match which {
            Trait::Encode => self.field_ptr(),
            Trait::Decode => quote!(None),
        };
        description(
            self.item,
            fields,
            &Described {
                variant: index(at),
                form: &match (positional, self.form) {
                    (true, EnumForm::Index) => quote!(Indexed),
                    (true, _) => quote!(Array),
                    (false, _) => quote!(Map { deny: false }),
                },
                name: &layout_name(&variant.ident),
                mode: self.mode,
                container: Container {
                    map: !positional,
                    ..self.container(&owner, which)
                },
                glue,
                leads: None,
            },
            |field| {
                format!(
                    "{variant}::{member}",
                    variant = variant.ident,
                    member = field.member.to_token_stream()
                )
            },
            |field| {
                self.placement
                    .offset(&variant.ident, &shadow.ident, Some(&field.member))
            },
        )
    }

    /// Each variant's payload, coded.
    fn payloads(&self, which: Trait) -> Vec<TokenStream> {
        let direction = which.direction();
        self.variants
            .iter()
            .zip(self.shadows)
            .enumerate()
            .map(|(at, (variant, shadow))| {
                let owner = owner(&self.item.ident, variant);
                let v = Literal::u8_unsuffixed(index(at));
                let walk = match which {
                    Trait::Encode => quote!(__d::struct_encoding::<Self, #v>()),
                    Trait::Decode => quote!(__d::struct_decoding::<'de, Self, #v>()),
                };
                let (offset, payload) = match &variant.payload {
                    Payload::Unit => (quote!(0), quote!(Unit)),
                    Payload::Newtype(field) => {
                        let ty = &field.ty;
                        let joined = matches!(self.form, EnumForm::Internal { .. })
                            .then(|| quote!(__p::map_form::<#ty, #direction>();));
                        let coding = coding(field, 0, self.container(&owner, which));
                        (
                            shadow
                                .as_ref()
                                .filter(|_| self.repr != Repr::Rust)
                                .map_or_else(
                                    || quote!(0),
                                    |shadow| {
                                        self.placement.offset(&variant.ident, &shadow.ident, None)
                                    },
                                ),
                            quote!(Newtype({ #joined #coding })),
                        )
                    }
                    Payload::Struct(_) => (quote!(0), quote!(Map(#walk))),
                    Payload::Positional(_) => (quote!(0), quote!(Array(#walk))),
                };
                let name = variant.ident.to_string();
                quote!(__d::Variant { name: #name, at: #offset, payload: __d::Payload::#payload })
            })
            .collect()
    }

    /// The heads `variant` can start with.
    fn head(&self, variant: &Variant) -> TokenStream {
        let owner = owner(&self.item.ident, variant);
        let unit = matches!(variant.payload, Payload::Unit);
        match (self.form, &variant.payload) {
            (EnumForm::Untagged { .. }, Payload::Unit) => quote!(__p::Lead::NULL),
            (EnumForm::Untagged { .. }, Payload::Newtype(field)) => {
                starts(field, 0, self.container(&owner, Trait::Decode))
            }
            (EnumForm::Untagged { .. } | EnumForm::Index, Payload::Positional(_)) => {
                quote!(__p::Lead::ARRAY)
            }
            (EnumForm::CborTag, _) => {
                let tag = variant.cbor_tag;
                quote!(__p::Lead::tagged(#tag))
            }
            (EnumForm::External, _) if unit => quote!(__p::Lead::TEXT),
            (EnumForm::Index, _) if unit => quote!(__p::Lead::UINT.union(__p::Lead::NINT)),
            (EnumForm::Index, _) => quote!(__p::Lead::ARRAY),
            (
                EnumForm::External
                | EnumForm::Internal { .. }
                | EnumForm::Adjacent { .. }
                | EnumForm::Untagged { .. },
                _,
            ) => quote!(__p::Lead::MAP),
        }
    }

    /// One frame over each variant's payload; an internally tagged unit variant decodes through an
    /// empty payload map.
    fn stack(&self, which: Trait) -> TokenStream {
        level(
            &self
                .variants
                .iter()
                .map(|variant| {
                    let owner = owner(&self.item.ident, variant);
                    let container = self.container(&owner, which);
                    match &variant.payload {
                        Payload::Unit if matches!(self.form, EnumForm::Internal { .. }) => {
                            level(&[])
                        }
                        Payload::Unit => quote!(()),
                        Payload::Newtype(field) => stack_of(field, 0, container),
                        Payload::Struct(fields) | Payload::Positional(fields) => {
                            stack(fields, container)
                        }
                    }
                })
                .collect::<Vec<_>>(),
        )
    }

    fn field_ptr(&self) -> TokenStream {
        match self.repr {
            Repr::Rust => quote!(Some(__p::field_ptr_of::<Self>)),
            Repr::U8 | Repr::CU8 => quote!(None),
        }
    }

    /// How the encoder reads the enum's variant and its fields.
    fn indexed(&self) -> TokenStream {
        let field_ptr = self.field_ptr();
        let index = match self.repr {
            Repr::Rust => quote!(__p::index_of::<Self>),
            Repr::U8 | Repr::CU8 => quote!(__p::index_tag),
        };
        let keyed = match (self.form, self.directions) {
            (EnumForm::Untagged { by_keys: true }, Directions::Both) => {
                let decoder = super::by_keys::decoder(self.item);
                Some(quote! {
                    const KEYED: Option<[&'static __d::EncOps; 2]> = Some([
                        &__p::KeysEncoding::<#decoder, true>::OPS,
                        &__p::KeysEncoding::<#decoder, false>::OPS,
                    ]);
                })
            }
            (EnumForm::Untagged { by_keys: true }, Directions::Encode | Directions::Decode) => {
                Some(
                    quote!(::core::compile_error!("cbor-static: a `by_keys` enum derives `Cbor`, both directions in one derive, so that encoding refuses a map whose keys a variant before its own accepts");),
                )
            }
            _ => None,
        };
        let (ident, named) = (&self.item.ident, &self.params.named);
        let codec = codec_generics(self.item, Trait::Encode);
        let (generics, _, bounds) = codec.split_for_impl();
        quote! {
            impl #generics __d::Indexed for #ident #named #bounds {
                const INDEX: __d::IndexFn = #index;
                const FIELD_PTR: Option<__d::FieldPtrFn> = #field_ptr;
                #keyed
            }
        }
    }

    /// How the decoder makes each variant of its payload.
    fn assembled(&self) -> TokenStream {
        let count = Literal::usize_unsuffixed(self.variants.len());
        let assembles = (0..self.variants.len()).map(|at| {
            let at = Literal::u8_unsuffixed(index(at));
            match self.repr {
                Repr::Rust => quote!(__d::assembles::<Self, #at>()),
                Repr::U8 | Repr::CU8 => quote!(__p::write_tag::<#at>),
            }
        });
        let (ident, named) = (&self.item.ident, &self.params.named);
        let codec = codec_generics(self.item, Trait::Decode);
        let (generics, _, bounds) = codec.split_for_impl();
        quote! {
            impl #generics __d::Assembled<'de, #count> for #ident #named #bounds {
                const ASSEMBLES: [__d::WriteFn; #count] = [#(#assembles),*];
            }
        }
    }
}

/// The glue a Rust-repr enum's encoding (`EnumGlue`) and decoding (`Assemble`) go through, each with
/// the direction that uses it. A struct variant's fields are asked for by their place in its layout,
/// which in a key order other than declaration order is the sorted one.
fn glue(
    Enumeration {
        item,
        variants,
        shadows,
        repr,
        mode,
        directions,
        params:
            Params {
                declared,
                named,
                bounds,
                ..
            },
        ..
    }: &Enumeration,
) -> TokenStream {
    if *repr != Repr::Rust {
        return TokenStream::new();
    }
    let ident = &item.ident;
    let enum_glue = derives(*directions, Trait::Encode).then(|| {
        let indices = variants.iter().enumerate().map(|(at, variant)| {
            let at = Literal::u8_unsuffixed(index(at));
            let name = &variant.ident;
            quote!(Self::#name { .. } => #at)
        });
        let pointers = variants
            .iter()
            .enumerate()
            .flat_map(|(at, variant)| pointers(at, variant, *mode));
        let codec = codec_generics(item, Trait::Encode);
        let (generics, _, bounds) = codec.split_for_impl();
        quote! {
            #[automatically_derived]
            impl #generics __p::EnumGlue for #ident #named #bounds {
                fn variant_index(&self) -> u8 { match self { #(#indices),* } }
                fn field_ptr(&self, field: u8) -> *const u8 {
                    match (self, field) { #(#pointers,)* _ => ::core::ptr::null() }
                }
            }
        }
    });
    let assembles = variants
        .iter()
        .zip(*shadows)
        .enumerate()
        .filter(|_| derives(*directions, Trait::Decode))
        .map(|(at, (variant, shadow))| {
            let at = Literal::u8_unsuffixed(index(at));
            let name = &variant.ident;
            let (shadow_ty, build) = match (&variant.payload, shadow) {
                (Payload::Newtype(_), Some(s)) => (s.ty.clone(), quote!(Self::#name(shadow))),
                (Payload::Struct(fields) | Payload::Positional(fields), Some(s)) => {
                    let moves = fields.iter().map(|Field { member, .. }| {
                        let in_shadow = shadowed(member);
                        quote!(#member: shadow.#in_shadow)
                    });
                    (s.ty.clone(), quote!(Self::#name { #(#moves),* }))
                }
                _ => (quote!(()), quote!({ let () = shadow; Self::#name })),
            };
            quote! {
                #[automatically_derived]
                impl #declared __p::Assemble<#at> for #ident #named #bounds {
                    type Shadow = #shadow_ty;
                    fn assemble(shadow: Self::Shadow) -> Self { #build }
                }
            }
        });
    quote!(#enum_glue #(#assembles)*)
}

/// The arms that find `variant`'s fields.
fn pointers(at: usize, variant: &Variant, mode: Mode) -> Vec<TokenStream> {
    let name = &variant.ident;
    let sorted = mode != Mode::Declared && matches!(variant.payload, Payload::Struct(_));
    let v = Literal::u8_unsuffixed(index(at));
    match &variant.payload {
        Payload::Unit => vec![],
        Payload::Newtype(_) => {
            vec![quote!((Self::#name(value), 0) => ::core::ptr::from_ref(value).cast())]
        }
        Payload::Struct(fields) | Payload::Positional(fields) => fields
            .iter()
            .enumerate()
            .map(|(place, Field { member, .. })| {
                let place = Literal::u8_unsuffixed(index(place));
                if sorted {
                    quote!((Self::#name { #member: value, .. }, field) if const { <Self as __d::Described<__p::Encoding, #v>>::SORTED }.get(usize::from(field)) == Some(&#place) => ::core::ptr::from_ref(value).cast())
                } else {
                    quote!((Self::#name { #member: value, .. }, #place) => ::core::ptr::from_ref(value).cast())
                }
            })
            .collect(),
    }
}

fn tagging(form: &EnumForm) -> TokenStream {
    match form {
        EnumForm::External => quote!(__d::Tagging::External),
        EnumForm::Index => quote!(__d::Tagging::Index),
        EnumForm::CborTag => quote!(__d::Tagging::CborTag),
        EnumForm::Internal { tag } => quote!(__d::Tagging::Internal(#tag)),
        EnumForm::Adjacent { .. } => quote!(__d::Tagging::Adjacent),
        EnumForm::Untagged { by_keys: false } => quote!(__d::Tagging::Untagged),
        EnumForm::Untagged { by_keys: true } => quote!(__d::Tagging::ByKeys),
    }
}

/// How the layout identifies each variant. An untagged variant's heads depend on its payload type,
/// so the layout holds a placeholder that only the decoder's own layout fills in.
pub fn variant_keys(form: &EnumForm, variants: &[Variant]) -> Vec<TokenStream> {
    match form {
        EnumForm::Index => discriminants(variants)
            .into_iter()
            .map(|discriminant| quote!(__p::Key::Int(#discriminant)))
            .collect(),
        EnumForm::CborTag => variants
            .iter()
            .filter_map(|variant| variant.cbor_tag)
            .map(|tag| quote!(__p::Key::Tag(#tag)))
            .collect(),
        EnumForm::Untagged { .. } => variants
            .iter()
            .map(|_| quote!(__p::Key::Lead(__p::Lead::NONE)))
            .collect(),
        EnumForm::External | EnumForm::Internal { .. } | EnumForm::Adjacent { .. } => variants
            .iter()
            .map(|variant| text_key(&variant.name))
            .collect(),
    }
}

/// Entries after the variants: the tag and content keys of internally and adjacently tagged enums.
fn extras(form: &EnumForm) -> Vec<TokenStream> {
    match form {
        EnumForm::Internal { tag } => vec![text_key(tag)],
        EnumForm::Adjacent { tag, content } => vec![text_key(tag), text_key(content)],
        EnumForm::External | EnumForm::Index | EnumForm::CborTag | EnumForm::Untagged { .. } => {
            vec![]
        }
    }
}

/// Each variant's discriminant as Rust assigns it: the one written, or one more than the one
/// before, starting from 0. Each is the last one written plus a count, so the tokens grow
/// linearly with the variants.
fn discriminants(variants: &[Variant]) -> Vec<TokenStream> {
    variants
        .iter()
        .scan(None, |last: &mut Option<(TokenStream, i64)>, variant| {
            let (base, after) = match (&variant.discriminant, last.take()) {
                (Some(written), _) => (quote!((#written) as i64), 0),
                (None, Some((base, after))) => (base, after + 1),
                (None, None) => (quote!(0), 0),
            };
            let offset = Literal::i64_unsuffixed(after);
            let discriminant = quote!(#base + #offset);
            *last = Some((base, after));
            Some(discriminant)
        })
        .collect()
}

/// The fields of a payload the enum describes itself.
const fn inline(payload: &Payload) -> Option<&Vec<Field>> {
    match payload {
        Payload::Struct(fields) | Payload::Positional(fields) => Some(fields),
        Payload::Unit | Payload::Newtype(_) => None,
    }
}

fn index(at: usize) -> u8 {
    u8::try_from(at).unwrap_or(u8::MAX)
}

fn layout_name(variant: &Ident) -> String {
    format_ident!("LAYOUT_{variant}", variant = variant).to_string()
}
