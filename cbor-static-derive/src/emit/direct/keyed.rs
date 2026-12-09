//! Map structs keyed by integers: an entry per kept field under its key, which the layout holds,
//! read in any order through the runtime's key table, and written in declared order.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use super::{absent, coded_alone, skipped};
use crate::model::{Field, Key};

/// Fields read and written as map entries under integer keys, each at its index in the layout,
/// which holds the keys: the keyed ones by key, the skipped ones defaulted.
pub struct Keyed<'a> {
    fields: Vec<(u8, &'a Field)>,
    deny: bool,
}

/// Integer keys alone, at least one: a map with none takes the text-keyed engine's ops.
pub fn keyed(fields: &[Field], deny: bool) -> Option<Keyed<'_>> {
    let integer = |field: &Field| matches!(field.key, Key::Int(_) | Key::Label { .. });
    fields.iter().any(integer).then_some(())?;
    fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            ((integer(field) || matches!(field.key, Key::Skipped)) && coded_alone(field))
                .then(|| Some((u8::try_from(index).ok()?, field)))
                .flatten()
        })
        .collect::<Option<_>>()
        .map(|fields| Keyed { fields, deny })
}

impl Keyed<'_> {
    pub fn kept(&self) -> impl Iterator<Item = &(u8, &Field)> {
        self.fields
            .iter()
            .filter(|(_, field)| !matches!(field.key, Key::Skipped))
    }

    pub fn types(&self) -> Vec<&syn::Type> {
        self.kept().map(|(_, field)| &field.ty).collect()
    }

    /// Reads the entries of a map, whose keys `layout` holds, into `value`, built by `ctor`.
    pub fn read(&self, ctor: &TokenStream, layout: &TokenStream) -> TokenStream {
        let deny = self.deny;
        let slot = |index: &u8| format_ident!("__v{index}");
        let slots = self.kept().map(|(index, _)| slot(index));
        let arms = self.kept().map(|(index, Field { ty, .. })| {
            let slot = slot(index);
            quote!(#index => #slot = ::core::option::Option::Some(__reader.value::<#ty>()?),)
        });
        let values = self.fields.iter().map(|(index, field)| {
            let value = if let Key::Skipped = field.key {
                skipped(field)
            } else {
                let slot = slot(index);
                let absent = absent(field);
                quote!(__reader.or_absent(#index, #slot, #absent)?)
            };
            let member = &field.member;
            quote!(#member: #value)
        });
        quote! {
            let mut __entries = __reader.map()?;
            #(let mut #slots = ::core::option::Option::None;)*
            while let ::core::option::Option::Some(__field) = __entries.field::<#deny>(__reader, #layout)? {
                match __field {
                    #(#arms)*
                    _ => {}
                }
            }
            let value = #ctor { #(#values,)* };
            __entries.finish(__reader);
            ::core::result::Result::Ok(value)
        }
    }

    /// Writes the map, whose keys `layout` holds, with an entry per kept field, each reached by its
    /// expression in `values`, except an absent one that `skip_serializing_if` omits.
    pub fn write(&self, values: &[TokenStream], layout: &TokenStream) -> TokenStream {
        let entries = self.kept().zip(values).map(|((index, field), value)| {
            if field.omit_if_absent {
                quote!((#index, &__p::direct::Omittable(#value) as &dyn __p::direct::Value))
            } else {
                quote!((#index, #value as &dyn __p::direct::Value))
            }
        });
        quote!(writer.entries(#layout, &[#(#entries),*]))
    }
}
