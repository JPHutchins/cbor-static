//! `#[cbor(range = ..)]` and `#[cbor(literal = ..)]`: the type the derive writes for a field's range
//! or literal, which admits the values the field may hold.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Expr;

use super::Trait;

/// The check of a `ty` field's `value` under `range`.
pub fn ranged(ty: &impl ToTokens, range: &Expr) -> TokenStream {
    let occupied = occupied(ty, range);
    quote! {
        #occupied
        __p::ranged(__value).is_none_or(|__leaf| (#range).contains(__leaf))
    }
}

/// The assertion that `range` holds a value of a `ty` field, where its bounds are known to be
/// constants of the field's integer type: a range's bounds share one type, so beside an integer or
/// byte literal a name is an integer too.
fn occupied(ty: &impl ToTokens, range: &Expr) -> Option<TokenStream> {
    use quote::quote_spanned;
    use syn::spanned::Spanned;
    use syn::{ExprRange, RangeLimits};

    let Expr::Range(ExprRange {
        start,
        limits,
        end: Some(end),
        ..
    }) = range
    else {
        return None;
    };
    let (start, end) = (start.as_deref().map(bare), bare(end));
    let bounds = || start.into_iter().chain([end]);
    if !bounds().any(is_integer) || !bounds().all(|bound| is_integer(bound) || is_name(bound)) {
        return None;
    }
    let start = start.map_or_else(|| quote!(__Bound::MIN), ToTokens::to_token_stream);
    let ordered = match limits {
        RangeLimits::HalfOpen(_) => quote!(__START < __END),
        RangeLimits::Closed(_) => quote!(__START <= __END),
    };
    let ty = lifetimes_renamed(ty.to_token_stream(), "static");
    let assertion = quote_spanned! {range.span()=>
        ::core::assert!(#ordered, "cbor-static: `range` holds no value")
    };
    Some(quote! {
        const _: () = {
            type __Bound = <#ty as __p::Ranged>::Bound;
            const __START: __Bound = #start;
            const __END: __Bound = #end;
            #assertion
        };
    })
}

/// `expr` out of its parentheses, which a lint would refuse around a constant's whole value.
fn bare(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => bare(&paren.expr),
        Expr::Group(group) => bare(&group.expr),
        other => other,
    }
}

fn is_integer(expr: &Expr) -> bool {
    use syn::{ExprLit, ExprUnary, Lit, UnOp};

    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Int(_) | Lit::Byte(_),
            ..
        }) => true,
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => is_integer(bare(expr)),
        _ => false,
    }
}

const fn is_name(expr: &Expr) -> bool {
    matches!(expr, Expr::Path(_))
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
    let admitting = lifetimes_renamed(ty.to_token_stream(), "__l");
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

/// `tokens` with each lifetime but `'static` renamed `name`: inside another item, a field type
/// can't name the lifetimes of its own.
fn lifetimes_renamed(tokens: TokenStream, name: &str) -> TokenStream {
    use proc_macro2::{Group, Ident, TokenTree};

    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees
        .iter()
        .enumerate()
        .map(|(at, tree)| {
            match tree {
            TokenTree::Group(group) => TokenTree::Group(Group::new(
                group.delimiter(),
                lifetimes_renamed(group.stream(), name),
            )),
            TokenTree::Ident(lifetime)
                if lifetime != "static"
                    && at.checked_sub(1).and_then(|before| trees.get(before)).is_some_and(
                        |before| matches!(before, TokenTree::Punct(tick) if tick.as_char() == '\''),
                    ) =>
            {
                TokenTree::Ident(Ident::new(name, lifetime.span()))
            }
            other => other.clone(),
        }
        })
        .collect()
}
