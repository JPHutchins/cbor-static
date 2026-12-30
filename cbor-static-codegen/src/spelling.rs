//! How a type or an expression is spelled, which is all that code without rustc's types can read.

use syn::{Expr, PathSegment, Type};

/// `expr` out of its parentheses, which a lint would refuse around a constant's whole value, and of
/// the invisible groups a macro passes an `expr` in.
#[must_use]
pub fn ungrouped(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => ungrouped(&paren.expr),
        Expr::Group(group) => ungrouped(&group.expr),
        other => other,
    }
}

/// `ty` without the parentheses, or the invisible group a macro's `$t:ty` adds, around it.
#[must_use]
pub fn ungrouped_type(ty: &Type) -> &Type {
    match ty {
        Type::Group(group) => ungrouped_type(&group.elem),
        Type::Paren(paren) => ungrouped_type(&paren.elem),
        other => other,
    }
}

/// Whether `ty` is spelled as a `name`, whatever its module: a `Vec` is heapless or alloc.
#[must_use]
pub fn is_named(ty: &Type, name: &str) -> bool {
    last_segment(ty).is_some_and(|segment| segment.ident == name)
}

/// The first type argument of `ty`: the `T` of `Option<T>` or of `Vec<T, N>`.
pub fn first_argument(ty: &Type) -> Option<&Type> {
    use syn::{GenericArgument, PathArguments};

    match &last_segment(ty)?.arguments {
        PathArguments::AngleBracketed(arguments) => match arguments.args.first()? {
            GenericArgument::Type(inner) => Some(inner),
            _ => None,
        },
        PathArguments::None | PathArguments::Parenthesized(_) => None,
    }
}

fn last_segment(ty: &Type) -> Option<&PathSegment> {
    match ungrouped_type(ty) {
        Type::Path(path) => path.path.segments.last(),
        _ => None,
    }
}
