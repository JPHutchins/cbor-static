mod attrs;
mod case;
mod distinct;
mod enums;
mod fields;

use core::ops::Deref;

use proc_macro2::Span;
use syn::spanned::Spanned as _;
use syn::{
    Attribute, Data, DeriveInput, Expr, ExprRange, Generics, Ident, Lifetime, Member, Path, Type,
};

pub use attrs::ungrouped;
use attrs::{Positional, StructAttrs};
use enums::enumeration;
pub use fields::first_argument;
use fields::{bare, fields_of, holds, is_named, lone, positional, ungrouped as ungrouped_type};

const MAX_FIELDS: usize = 64;

/// Which of the codec traits to implement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Directions {
    Encode,
    Decode,
    Both,
}

pub struct Item {
    pub ident: Ident,
    /// Every parameter, the lifetime included.
    pub generics: Generics,
    pub shape: Shape,
    /// `#[cbor(max_encoded_len)]`: whether the item implements `MaxEncodedLen`.
    pub max_encoded_len: bool,
    /// `#[cbor(streaming)]`: whether the item's slice calls use the streaming engine.
    pub streaming: bool,
}

/// The wire shape of a struct follows serde: a unit struct is `null`, a newtype struct its
/// field, and a tuple struct an array.
pub enum Shape {
    Struct {
        fields: Fields,
        form: StructForm,
        order: Mode,
    },
    Unit,
    /// A newtype or `transparent` struct, which a key order makes a deterministic root of its
    /// field.
    Newtype {
        field: Box<Field>,
        order: Mode,
    },
    Enum {
        variants: Vec<Variant>,
        repr: Repr,
        form: EnumForm,
        offsets: Offsets,
        order: Mode,
    },
}

/// The key order a type writes its own maps in.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Declaration order.
    #[default]
    Declared,
    /// `deterministic`: RFC 8949 §4.2.1, bytewise by the keys' encodings, sorted at compile time.
    Bytewise,
    /// `length_first`: RFC 8949 §4.2.3, shorter encodings first.
    LengthFirst,
}

/// Where a primitive-`repr` enum's payload offsets come from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Offsets {
    /// `offset_of!` on `#[repr(C)]` shadow structs laid out as RFC 2195 lays out the variants.
    Shadows,
    /// `offset_of!` on the enum's variants themselves (`#[cbor(offset_of_enum)]`), which needs
    /// `#![feature(offset_of_enum)]` in the deriving crate.
    Enum,
}

/// How a struct is laid out on the wire.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StructForm {
    Map {
        unknown: Unknown,
    },
    Array,
    /// `#[cbor(sequence)]`: the array form's fields as consecutive top-level items, with no head.
    Sequence,
}

/// What decoding does with a map entry no field claims.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Unknown {
    Skip,
    Deny,
}

/// How an enum identifies its variant on the wire.
pub enum EnumForm {
    External,
    Index,
    CborTag,
    Internal {
        tag: String,
    },
    Adjacent {
        tag: String,
        content: String,
    },
    /// `by_keys`: map variants told apart by the keys a map holds.
    Untagged {
        by_keys: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repr {
    Rust,
    U8,
    CU8,
}

/// A field's map key.
pub enum Key {
    Text(String),
    Int(i64),
    /// Variant `variant` of the C-like enum `label`, whose discriminant is the key.
    Label {
        label: Path,
        variant: Ident,
    },
    /// A tuple or `array` struct's field, identified by its position alone.
    Position,
    /// A `skip`ped field, which no key names: never written, and given its default on decode.
    Skipped,
    /// A `flatten`ed field, which has no key of its own: its type's entries join its struct's map
    /// in its place.
    Flattened,
    /// A `sequence` struct's flattened last field, a `Vec` of `array` structs: each element's
    /// fields as consecutive items, as long as the next item's head starts one.
    Repeated,
    /// An `other` field, which no key names: its struct's unknown entries go to it.
    Other,
}

/// What decoding writes into a field that its container lacks.
#[derive(Default)]
pub enum Fallback {
    /// What the field's type writes: `None` for an `Option`; for any other type, nothing, so a
    /// field with a key or a position is required. A `skip`ped field takes `T::default()`.
    #[default]
    Type,
    /// `default`: `T::default()`.
    Default,
    /// `default = "path"`: what `path()` returns.
    Path(Path),
}

pub struct Field {
    pub member: Member,
    /// The field where it was described. A refusal points here, or at the part of the field that it
    /// is about, by the span of `member`, `ty` or `with_module`.
    pub span: Span,
    pub ty: Type,
    pub key: Key,
    pub default: Fallback,
    /// `skip_serializing_if`: an `Option` that is not written when absent.
    pub skip_if_none: bool,
    /// `#[cbor(bytes)]`: the type's byte-string encoding, not its own.
    pub bytes: bool,
    /// `#[cbor(min_len = M)]` and `max_len = N`, `range` or `literal`.
    pub bound: Option<Bound>,
    /// `#[cbor(with = module)]`: the module that writes and reads the field.
    pub with_module: Option<Path>,
}

/// What a field's value is checked against as it is written and read.
pub enum Bound {
    /// `min_len`, `max_len` or both.
    Len(Len),
    /// `range = a..=b`: the value is in the range.
    Range(ExprRange),
    /// `literal = v`: the value is `v`.
    Literal(Expr),
}

/// What a field's `len()` is bounded by: `min_len`, `max_len`, or both.
pub enum Len {
    AtLeast(Expr),
    AtMost(Expr),
    Between(Expr, Expr),
}

/// The fields of a struct or a variant, read in their wire order: as declared, with the `skip`ped
/// ones last, which an `array` struct needs and a map does not mind.
pub struct Fields {
    wire: Vec<Field>,
    declared: Vec<Member>,
}

pub struct Variant {
    pub ident: Ident,
    pub name: String,
    pub cbor_tag: Option<u64>,
    /// The discriminant written as `= expr`; others follow the one before, as in Rust.
    pub discriminant: Option<Expr>,
    pub payload: Payload,
}

pub enum Payload {
    Unit,
    /// A positional field, as a tuple struct's are.
    Newtype(Box<Field>),
    Struct(Fields),
    /// A tuple variant of other than one field, or an `array` struct variant: its fields as an
    /// `array` struct's, the tuple variant's never omitted.
    Positional(Fields),
}

impl Item {
    /// The one lifetime the item may borrow input for.
    pub(crate) fn lifetime(&self) -> Option<&Lifetime> {
        use syn::GenericParam;

        self.generics.params.iter().find_map(|param| match param {
            GenericParam::Lifetime(def) => Some(&def.lifetime),
            GenericParam::Type(_) | GenericParam::Const(_) => None,
        })
    }
}

impl Shape {
    /// The fields it holds, an enum's those of each variant in turn.
    pub(crate) fn fields(&self) -> Vec<&Field> {
        match self {
            Self::Struct { fields, .. } => fields.iter().collect(),
            Self::Unit => Vec::new(),
            Self::Newtype { field, .. } => vec![field.as_ref()],
            Self::Enum { variants, .. } => variants
                .iter()
                .flat_map(|variant| variant.payload.fields())
                .collect(),
        }
    }
}

impl Repr {
    /// Its tables write and read each variant's position as its tag byte, which holds only while
    /// every discriminant is implicit; any other enum takes the glue, as one without a `repr` does.
    pub(crate) fn of_tables(self, variants: &[Variant]) -> Self {
        if variants
            .iter()
            .any(|variant| variant.discriminant.is_some())
        {
            Self::Rust
        } else {
            self
        }
    }
}

impl Payload {
    pub(crate) fn fields(&self) -> &[Field] {
        match self {
            Self::Unit => &[],
            Self::Newtype(field) => core::slice::from_ref(field.as_ref()),
            Self::Struct(fields) | Self::Positional(fields) => fields,
        }
    }
}

impl Field {
    /// A required field of `ty` that none of its other attributes changes.
    pub fn plain(member: Member, span: Span, ty: Type, key: Key) -> Self {
        Self {
            member,
            span,
            ty,
            key,
            default: Fallback::Type,
            skip_if_none: false,
            bytes: false,
            bound: None,
            with_module: None,
        }
    }

    /// How its type is written: as its byte string under `bytes`, and checked by its bound.
    pub(crate) const fn coding(&self) -> (bool, Option<&Bound>) {
        (self.bytes, self.bound.as_ref())
    }

    /// Whether, in an `array` or `sequence` struct, it is omitted when absent, and present on decode
    /// when the element count leaves room for it, or in a sequence, when the next item's head
    /// starts it.
    pub(crate) const fn counted(&self) -> bool {
        self.skip_if_none || matches!(self.key, Key::Repeated)
    }

    /// Whether its type says that it is absent, as `None`.
    pub(crate) fn absent_as_none(&self) -> bool {
        self.with_module.is_none() && is_named(&self.ty, "Option")
    }

    /// What decoding writes into it when its container lacks it: `None` is an `Option`'s default,
    /// and a `skip`ped field always takes one.
    pub(crate) fn fallback(&self) -> &Fallback {
        match (&self.key, &self.default) {
            (Key::Skipped, Fallback::Type) => &Fallback::Default,
            (
                Key::Text(_)
                | Key::Int(_)
                | Key::Label { .. }
                | Key::Position
                | Key::Flattened
                | Key::Repeated
                | Key::Other,
                Fallback::Default,
            ) if self.absent_as_none() => &Fallback::Type,
            (_, written) => written,
        }
    }

    /// Whether a map leaves out its entry when it is absent.
    pub(crate) const fn omitted_from_map(&self) -> bool {
        self.skip_if_none || matches!(self.key, Key::Skipped | Key::Other)
    }

    /// Whether a positional container leaves it out when it is absent: where any field is
    /// `counted`, each that is, and elsewhere an `Option` at the end. A tuple's is never omitted.
    pub(crate) fn omitted_by_place(&self, counted: bool) -> bool {
        match (&self.key, &self.member) {
            (Key::Skipped, _) => true,
            _ if counted => self.counted(),
            (Key::Position, Member::Named(_)) => self.absent_as_none(),
            _ => false,
        }
    }
}

/// Whether each of `fields` is left out when it is absent, by a positional container or by a map.
pub(crate) fn omitted(fields: &[Field], positional: bool) -> impl Iterator<Item = bool> {
    let counted = fields.iter().any(Field::counted);
    fields.iter().map(move |field| {
        if positional {
            field.omitted_by_place(counted)
        } else {
            field.omitted_from_map()
        }
    })
}

impl Fields {
    /// Its members in the order they are declared in, which a primitive-`repr` enum lays them out
    /// in.
    pub(crate) fn declared(&self) -> impl Iterator<Item = &Field> {
        self.declared
            .iter()
            .filter_map(|member| self.wire.iter().find(|field| field.member == *member))
    }
}

impl From<Vec<Field>> for Fields {
    fn from(fields: Vec<Field>) -> Self {
        let declared = fields.iter().map(|field| field.member.clone()).collect();
        let (skipped, kept): (Vec<Field>, Vec<Field>) = fields
            .into_iter()
            .partition(|field| matches!(field.key, Key::Skipped));
        Self {
            wire: kept.into_iter().chain(skipped).collect(),
            declared,
        }
    }
}

impl Deref for Fields {
    type Target = [Field];

    fn deref(&self) -> &[Field] {
        &self.wire
    }
}

impl Item {
    pub fn parse(ast: &DeriveInput) -> syn::Result<Self> {
        let shape = match &ast.data {
            Data::Struct(data) => match &data.fields {
                syn::Fields::Named(named) => structure(&ast.attrs, named.named.iter())?,
                syn::Fields::Unnamed(unnamed) => {
                    let (transparent, order) = tuple_attrs(&ast.attrs)?;
                    match (
                        <[Field; 1]>::try_from(positional(unnamed)?),
                        transparent,
                        order,
                    ) {
                        (Ok([field]), _, order) => Shape::Newtype {
                            field: Box::new(field),
                            order: order.unwrap_or_default(),
                        },
                        (Err(fields), false, order) => Shape::Struct {
                            fields: fields.into(),
                            form: StructForm::Array,
                            order: order.unwrap_or_default(),
                        },
                        (Err(_), true, _) => return Err(not_one_field()),
                    }
                }
                syn::Fields::Unit => {
                    bare(&ast.attrs, "a unit struct")?;
                    Shape::Unit
                }
            },
            Data::Enum(data) if data.variants.len() > MAX_FIELDS => {
                return Err(syn::Error::new(
                    ast.ident.span(),
                    "cbor-static: at most 64 variants per enum",
                ));
            }
            Data::Enum(data) => enumeration(&ast.attrs, data)?,
            Data::Union(data) => {
                return Err(syn::Error::new(
                    data.union_token.span,
                    "cbor-static: unions are unsupported",
                ));
            }
        };
        holds_not_itself(&ast.ident, &shape)?;
        flattens_no_parameter(&ast.generics, &shape)?;
        one_lifetime(&ast.generics)?;
        Ok(Self {
            ident: ast.ident.clone(),
            generics: ast.generics.clone(),
            shape,
            max_encoded_len: attrs::parse(&ast.attrs)?
                .iter()
                .any(|attr| matches!(attr.value, attrs::Attr::MaxEncodedLen)),
            streaming: attrs::parse(&ast.attrs)?
                .iter()
                .any(|attr| matches!(attr.value, attrs::Attr::Streaming)),
        })
    }
}

/// A type that holds itself has no bounded depth; a bounded one nests a type parameter. The
/// derive names the field, where rustc would report E0072 or E0275, or, through a raw view such as
/// `ArrayRef`, E0391 on its count of nested decoders. A `skip`ped field is never coded and a
/// `with` field's module codes it, so either may hold the type behind a heap pointer.
fn holds_not_itself(ident: &Ident, shape: &Shape) -> syn::Result<()> {
    shape
        .fields()
        .into_iter()
        .filter(|field| !matches!(field.key, Key::Skipped) && field.with_module.is_none())
        .find(|field| holds(&field.ty, ident))
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(
                field.ty.span(),
                format!(
                    "cbor-static: `{ident}` holds itself; a recursive type takes a type parameter \
                     at the recursive field, in an owned container such as `Option` or a `Vec`, \
                     nested to the depth it allows and ended by `cbor_static::TooDeep`"
                ),
            ))
        })
}

fn structure<'a>(
    attrs: &[Attribute],
    mut fields: impl ExactSizeIterator<Item = &'a syn::Field>,
) -> syn::Result<Shape> {
    let attrs = attrs::parse(attrs)?
        .into_iter()
        .try_fold(StructAttrs::default(), StructAttrs::with)?;
    if attrs.transparent {
        return transparent(&attrs, &mut fields);
    }
    let form = match (
        attrs.positional,
        &attrs.keys,
        attrs.deny_unknown_fields,
        attrs.rename_all,
    ) {
        (Some(Positional::Sequence), None, false, None) => StructForm::Sequence,
        (Some(Positional::Sequence), ..) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `sequence` structs take neither `keys`, `deny_unknown_fields` \
                 nor `rename_all`",
            ));
        }
        (Some(Positional::Array), None, false, None) => StructForm::Array,
        (Some(Positional::Array), ..) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `array` structs take neither `keys`, `deny_unknown_fields` \
                 nor `rename_all`",
            ));
        }
        (None, Some(_), _, Some(_)) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `keys` names every key, so `rename_all` has nothing to rename",
            ));
        }
        (None, _, deny, _) => StructForm::Map {
            unknown: if deny { Unknown::Deny } else { Unknown::Skip },
        },
    };
    let fields = fields_of(fields, form, attrs.keys.as_ref(), attrs.rename_all)?;
    match (
        form,
        fields
            .iter()
            .filter(|field| matches!(field.key, Key::Other))
            .collect::<Vec<_>>()
            .as_slice(),
    ) {
        (
            StructForm::Map {
                unknown: Unknown::Deny,
            },
            [field, ..],
        ) => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: an `other` field takes the unknown entries `deny_unknown_fields` rejects",
        )),
        (_, [_, field, ..]) => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: a struct takes one `other` field",
        )),
        _ => Ok(Shape::Struct {
            fields,
            form,
            order: attrs.order.unwrap_or_default(),
        }),
    }
}

/// A named struct with `transparent`: exactly one field, which it is on the wire, and no other
/// struct attribute.
fn transparent<'a>(
    attrs: &StructAttrs,
    fields: &mut impl ExactSizeIterator<Item = &'a syn::Field>,
) -> syn::Result<Shape> {
    match (attrs, fields.len(), fields.next()) {
        (
            StructAttrs {
                keys: None,
                positional: None,
                deny_unknown_fields: false,
                rename_all: None,
                transparent: true,
                order,
            },
            1,
            Some(field),
        ) => {
            let member = Member::Named(
                field
                    .ident
                    .clone()
                    .ok_or_else(|| syn::Error::new(field.span(), "unnamed field"))?,
            );
            lone(field, member).map(|field| Shape::Newtype {
                field: Box::new(field),
                order: order.unwrap_or_default(),
            })
        }
        (_, 1, _) => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: a `transparent` struct takes no other struct attribute",
        )),
        _ => Err(not_one_field()),
    }
}

/// A tuple struct takes `transparent`, which it already is when it has one field, or a key order.
fn tuple_attrs(attrs: &[Attribute]) -> syn::Result<(bool, Option<Mode>)> {
    match attrs::parse(attrs)?
        .into_iter()
        .try_fold(StructAttrs::default(), StructAttrs::with)?
    {
        StructAttrs {
            keys: None,
            positional: None,
            deny_unknown_fields: false,
            rename_all: None,
            transparent,
            order,
        } => Ok((transparent, order)),
        _ => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: a tuple struct takes only `transparent`, `deterministic`, \
             `length_first`, `max_encoded_len` or `streaming`",
        )),
    }
}

fn not_one_field() -> syn::Error {
    syn::Error::new(
        Span::call_site(),
        "cbor-static: a `transparent` struct has exactly one field",
    )
}

/// A flattened field's entries are copied into its struct's at compile time, into arrays whose
/// shapes the field's type names; when that type is one of the item's own parameters, stable Rust
/// cannot borrow them for `'static` (#25).
fn flattens_no_parameter(generics: &Generics, shape: &Shape) -> syn::Result<()> {
    let Shape::Struct { fields, .. } = shape else {
        return Ok(());
    };
    fields
        .iter()
        .filter(|field| matches!(field.key, Key::Flattened))
        .find(|field| {
            generics
                .type_params()
                .any(|param| names_parameter(&field.ty, &param.ident))
        })
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(
                field.ty.span(),
                "cbor-static: a type parameter cannot be flattened yet; see \
                 https://github.com/JPHutchins/cbor-static/issues/25",
            ))
        })
}

/// Whether `ty` is the type parameter `param`, or an `Option` of it.
fn names_parameter(ty: &Type, param: &Ident) -> bool {
    matches!(ungrouped_type(ty), Type::Path(path) if path.qself.is_none() && path.path.is_ident(param))
        || (is_named(ty, "Option")
            && first_argument(ty).is_some_and(|inner| names_parameter(inner, param)))
}

/// Type and const parameters may join the item's one lifetime.
fn one_lifetime(generics: &Generics) -> syn::Result<()> {
    use syn::GenericParam;

    generics
        .params
        .iter()
        .try_fold(false, |found, param| match (found, param) {
            (found, GenericParam::Type(_) | GenericParam::Const(_)) => Ok(found),
            (false, GenericParam::Lifetime(def)) if def.bounds.is_empty() => Ok(true),
            (_, GenericParam::Lifetime(other)) => Err(syn::Error::new(
                other.span(),
                "cbor-static: at most one unbounded lifetime parameter is supported",
            )),
        })
        .map(drop)
}
