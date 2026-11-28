//! `#[cbor(range = ..)]` and `#[cbor(literal = ..)]`: the type the derive writes for a field's range
//! or literal, which admits the values the field may hold.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Expr;

use super::Trait;

/// The check of a `range` field's `value`.
pub fn ranged(range: &Expr) -> TokenStream {
    quote!(__p::ranged(__value).is_none_or(|__leaf| (#range).contains(__leaf)))
}

/// The check of a `literal` field's `value`.
pub fn literal(literal: &Expr) -> TokenStream {
    quote!(__p::literal(__value).is_none_or(|__leaf| *__leaf == (#literal)))
}

/// The kind of a `ty` field under `range` or `literal`: to encode, its own kind, `own`, behind
/// `check`; to decode, its type's leaf, which then checks the value.
pub fn admitted(
    ty: &impl ToTokens,
    check: &TokenStream,
    which: Trait,
    own: impl FnOnce() -> TokenStream,
) -> TokenStream {
    let admitting = lifetimes_renamed(ty.to_token_stream());
    let pattern = quote! {
        struct __Pattern;
        impl<'__l> __p::Admits<#admitting> for __Pattern {
            fn admits(__value: &#admitting) -> bool {
                #check
            }
        }
    };
    match which {
        Trait::Encode => {
            let own = own();
            quote!(&const { #pattern __p::encode_admitted::<#ty, __Pattern>(#own) })
        }
        Trait::Decode => {
            quote!({ #pattern <__p::Admitted<#ty, __Pattern> as __p::AdmittedDecode<'de>>::DECODE })
        }
    }
}

/// `tokens` with each lifetime but `'static` renamed `'__l`, which the pattern's impl declares, so
/// that a field type borrowing the item's lifetime names one the impl has.
fn lifetimes_renamed(tokens: TokenStream) -> TokenStream {
    use proc_macro2::{Group, Ident, TokenTree};

    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees
        .iter()
        .enumerate()
        .map(|(at, tree)| {
            match tree {
            TokenTree::Group(group) => TokenTree::Group(Group::new(
                group.delimiter(),
                lifetimes_renamed(group.stream()),
            )),
            TokenTree::Ident(name)
                if name != "static"
                    && at.checked_sub(1).and_then(|before| trees.get(before)).is_some_and(
                        |before| matches!(before, TokenTree::Punct(tick) if tick.as_char() == '\''),
                    ) =>
            {
                TokenTree::Ident(Ident::new("__l", name.span()))
            }
            other => other.clone(),
        }
        })
        .collect()
}
