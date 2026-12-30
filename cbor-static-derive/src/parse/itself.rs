//! `Self`, which derived code also writes outside the type's own impls, where it would be another
//! type, as the type's name.

use proc_macro2::{TokenStream, TokenTree};
use syn::DeriveInput;

/// `ast` with the type itself in place of each `Self`.
pub fn named(ast: &DeriveInput) -> syn::Result<DeriveInput> {
    use quote::{ToTokens as _, quote};
    use syn::{GenericParam, Generics};

    let tokens = ast.to_token_stream();
    if !names_itself(tokens.clone()) {
        return Ok(ast.clone());
    }
    let ident = &ast.ident;
    let constant = Generics {
        params: ast
            .generics
            .params
            .iter()
            .filter(|param| !matches!(param, GenericParam::Lifetime(_)))
            .cloned()
            .collect(),
        ..Generics::default()
    };
    let ((_, whole, _), (_, elided, _)) =
        (ast.generics.split_for_impl(), constant.split_for_impl());
    let (whole, elided) = (whole.as_turbofish(), elided.as_turbofish());
    syn::parse2(replaced(
        tokens,
        &quote!(#ident #whole),
        &quote!(#ident #elided),
    ))
}

fn names_itself(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == "Self",
        TokenTree::Group(group) => names_itself(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// `tokens` with `itself` in place of each `Self`, or in an attribute, whose expressions are
/// constants, `constant`, which names no lifetime.
fn replaced(tokens: TokenStream, itself: &TokenStream, constant: &TokenStream) -> TokenStream {
    use proc_macro2::Group;

    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees
        .iter()
        .enumerate()
        .flat_map(|(at, tree)| match tree {
            TokenTree::Group(group) => {
                let mut replacing = Group::new(
                    group.delimiter(),
                    replaced(
                        group.stream(),
                        if at.checked_sub(1).is_some_and(
                            |before| matches!(&trees[before], TokenTree::Punct(hash) if hash.as_char() == '#'),
                        ) {
                            constant
                        } else {
                            itself
                        },
                        constant,
                    ),
                );
                replacing.set_span(group.span());
                TokenStream::from(TokenTree::from(replacing))
            }
            TokenTree::Ident(ident) if ident == "Self" => itself
                .clone()
                .into_iter()
                .map(|mut tree| {
                    tree.set_span(ident.span());
                    tree
                })
                .collect(),
            other => other.clone().into(),
        })
        .collect()
}
