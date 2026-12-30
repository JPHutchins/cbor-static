//! Whether a type holds a value of itself, as far as its spelling says.

use syn::{Ident, Type};

/// Whether a field of type `ty` holds a value of the type `ident`: it is `ident` or `Self`, or an
/// array, a tuple or a container of the vocabulary that holds one. A type the derive does not know,
/// such as `Id<Node>` or `PhantomData<Self>`, may name the type without holding it, and a path into
/// another module may name another type; rustc refuses the recursion through a raw view this
/// misses.
pub fn holds(ty: &Type, ident: &Ident) -> bool {
    use syn::{GenericArgument, PathArguments};

    const HOLDERS: [&str; 14] = [
        "Option",
        "Nullable",
        "Tagged",
        "SelfDescribed",
        "AnyTag",
        "Embedded",
        "Wrapped",
        "Bounded",
        "ArrayRef",
        "MapRef",
        "Vec",
        "LinearMap",
        "BTreeMap",
        "Box",
    ];
    match ty {
        Type::Path(path) if path.qself.is_none() && path.path.is_ident("Self") => true,
        Type::Path(path) if path.qself.is_none() => path.path.segments.last().is_some_and(|last| {
            names(&path.path, ident)
                || (HOLDERS.contains(&last.ident.to_string().as_str())
                    && matches!(&last.arguments, PathArguments::AngleBracketed(arguments)
                    if arguments.args.iter().any(|argument| {
                        matches!(argument, GenericArgument::Type(inner) if holds(inner, ident))
                    })))
        }),
        Type::Array(array) => holds(&array.elem, ident),
        Type::Tuple(tuple) => tuple.elems.iter().any(|elem| holds(elem, ident)),
        Type::Paren(inner) => holds(&inner.elem, ident),
        Type::Group(inner) => holds(&inner.elem, ident),
        _ => false,
    }
}

/// Whether `path` names `ident` as the module defining it does: `Node` or `self::Node`.
fn names(path: &syn::Path, ident: &Ident) -> bool {
    match path
        .segments
        .iter()
        .map(|segment| &segment.ident)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [name] => *name == ident,
        [module, name] => *module == "self" && *name == ident,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_field_holds_its_type_directly_or_through_the_vocabulary() {
        use quote::format_ident;
        use syn::{Type, parse_quote};

        use super::holds;

        let node = format_ident!("Node");
        let holding: [Type; 13] = [
            parse_quote!(Node),
            parse_quote!(Self),
            parse_quote!(self::Node),
            parse_quote!(Option<Self>),
            parse_quote!([Node; 2]),
            parse_quote!((u32, Node)),
            parse_quote!(cbor_static::ArrayRef<'a, Node<'a>>),
            parse_quote!(heapless::Vec<Option<Node>, 4>),
            parse_quote!(ArrayRef<'a, Nullable<Node<'a>>>),
            parse_quote!(ArrayRef<'a, cbor_static::Wrapped<self::Node<'a>>>),
            parse_quote!(MapRef<'a, u8, Embedded<Node<'a>>>),
            parse_quote!(Box<AnyTag<Bounded<Node, 2>>>),
            parse_quote!(BTreeMap<u8, Node>),
        ];
        for ty in holding {
            assert!(holds(&ty, &node), "{ty}", ty = quote::quote!(#ty));
        }
        let naming: [Type; 6] = [
            parse_quote!(Id<Node>),
            parse_quote!(core::marker::PhantomData<Self>),
            parse_quote!(other::Node),
            parse_quote!(crate::other::Node),
            parse_quote!(self::other::Node),
            parse_quote!(u32),
        ];
        for ty in naming {
            assert!(!holds(&ty, &node), "{ty}", ty = quote::quote!(#ty));
        }
    }
}
