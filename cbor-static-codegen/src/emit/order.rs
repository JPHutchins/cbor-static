//! What a type's encoding commits to about map key order: its `Order`, the ops a root of it
//! selects, and the asserts that keep every map under a deterministic type sorted alike.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{Field, Mode};

/// What an `Encode` impl says about key order: the `Order` its type commits to, unless it
/// is the trait's `Any`, and the deterministic ops a root of this type selects.
pub struct Order {
    pub order: Option<TokenStream>,
    pub selects: Option<TokenStream>,
}

/// The `Order` of a type that writes its own maps in `mode`, and the ops a root of it selects.
pub fn ordered(mode: Mode) -> Order {
    Order {
        order: Some(order_of(mode)),
        selects: match mode {
            Mode::Declared => None,
            Mode::Bytewise => Some(quote!(__p::BYTEWISE)),
            Mode::LengthFirst => Some(quote!(__p::LENGTH_FIRST)),
        },
    }
}

fn order_of(mode: Mode) -> TokenStream {
    let order = match mode {
        Mode::Declared => quote!(Declared),
        Mode::Bytewise => quote!(Bytewise),
        Mode::LengthFirst => quote!(LengthFirst),
    };
    quote!(__p::Order::#order)
}

/// The `Order` of a type that writes no map of its own: its named parts', or in a key order other
/// than declaration order, that one.
pub fn joined(mode: Mode, parts: impl Iterator<Item = (String, TokenStream)>) -> Order {
    match mode {
        Mode::Declared => Order {
            order: Some(parts.fold(
                quote!(__p::Order::Any),
                |all, (_, part)| quote!(#all.join(#part)),
            )),
            selects: None,
        },
        Mode::Bytewise | Mode::LengthFirst => ordered(mode),
    }
}

/// In a key order other than declaration order, an assert that each named part's `Order` is that
/// one or `Any`, so every map under the type is sorted alike.
pub fn admitted(mode: Mode, parts: impl Iterator<Item = (String, TokenStream)>) -> TokenStream {
    if mode == Mode::Declared {
        return TokenStream::new();
    }
    let order = order_of(mode);
    parts
        .map(|(name, part)| {
            let message = format!("cbor-static: `{name}` does not sort its map keys the same way");
            quote!(::core::assert!(#order.admits(#part), #message);)
        })
        .collect()
}

pub fn part_orders(fields: &[Field]) -> impl Iterator<Item = (String, TokenStream)> + Clone {
    use quote::ToTokens as _;

    fields.iter().filter_map(|field| {
        Some((
            field.member.to_token_stream().to_string(),
            part_order(field)?,
        ))
    })
}

/// A field's `Order` as a part of its container: a `skip`ped field is never written, a
/// `#[cbor(bytes)]` field is a byte string, and a `with` field's module commits to no order.
fn part_order(field: &Field) -> Option<TokenStream> {
    use crate::model::Key;

    let ty = &field.ty;
    match field.key {
        Key::Skipped => None,
        _ if field.with_module.is_some() => Some(quote!(__p::Order::Conflict)),
        _ if field.bytes => None,
        Key::Text(_)
        | Key::Int(_)
        | Key::Label { .. }
        | Key::Position
        | Key::Flattened
        | Key::Repeated => Some(quote!(<#ty as ::cbor_static::Encode>::ORDER)),
        Key::Other => Some(quote!(<#ty as __p::Other>::ORDER)),
    }
}
