#![deny(unsafe_code)]
//! What a front end says about a type, as plain constants, and the descriptors, stacks' depths and
//! checks built from it: [`Described`] for a struct or a variant's fields, [`Enumerated`] for an
//! enum, and [`Coded`] for each field's type.

mod coded;
mod enums;
mod groups;
mod leads;
mod message;
mod structs;
mod wraps;

use core::marker::PhantomData;

use crate::schema::{DecKind, EncKind, Order};

pub use crate::engine::{EncOps, FieldPtrFn, IndexFn, WriteFn};
pub use coded::{
    Bytes, Captures, Coded, Counted, Flattens, Made, Repeats, Skips, Splices, Starts, With,
};
pub use enums::{
    Assembled, EnumShape, Enumerated, Indexed, Payload, Reads, Tagging, Variant, assembles,
    decodes_enum, encodes_enum, enum_decoding, enum_encoding, enum_facts, led, led_by_keys,
    variant_places,
};
pub use groups::{decodes_group, encodes_group, group_decoding, group_encoding, group_lead};
pub use leads::{LeadNames, Started, any_lead};
pub use structs::{
    Described, Form, Omission, Shape, Table, arrangement, decodes, encodes, kinds, names_in,
    places, struct_decoding, struct_encoding, struct_facts,
};
pub use wraps::{Wraps, decodes_wrapped, encodes_wrapped, wrap_decoding, wrap_encoding};

/// Encoding or decoding: the kind a type is described by, and what its container needs to know of
/// it besides.
pub trait Direction {
    type Kind: 'static;
    type Facts: 'static;
    /// What only the type itself can do for its descriptor.
    type Glue: 'static;
}

pub enum Encoding {}
pub struct Decoding<'de>(PhantomData<&'de ()>);

impl Direction for Encoding {
    type Kind = EncKind;
    type Facts = Order;
    type Glue = Option<crate::engine::FieldPtrFn>;
}

impl Direction for Decoding<'_> {
    type Kind = DecKind;
    type Facts = Decoded;
    type Glue = Option<crate::engine::WriteFn>;
}

/// What a container needs to know of a type it decodes.
#[derive(Clone, Copy)]
pub struct Decoded {
    pub contiguous: bool,
    pub nested: usize,
    pub denies_unknown: bool,
}

/// How a value is coded in one direction: its descriptor, the frames that takes, and its facts.
pub struct Coding<K: 'static, F> {
    pub kind: &'static K,
    pub depth: usize,
    pub facts: F,
    /// The entries it brings into its container, which flattens it.
    pub entries: Option<structs::Table<K>>,
    /// Whether, flattened into an array, its element count decides its omissible fields.
    pub counted: bool,
    /// Whether, flattened into an array, it has a `skip`ped field, which would sit among its
    /// parent's elements.
    pub skips: bool,
}

pub type CodingOf<D> = Coding<<D as Direction>::Kind, <D as Direction>::Facts>;

/// A struct's field.
pub struct Field<K: 'static, F> {
    pub name: &'static str,
    pub at: usize,
    pub omission: Omission,
    pub coding: Coding<K, F>,
}

pub type FieldsOf<D> = &'static [Field<<D as Direction>::Kind, <D as Direction>::Facts>];

/// `$next` folded over `$items` in a const function.
macro_rules! folded {
    ($items:expr, $init:expr, |$all:ident, $each:ident| $next:expr) => {{
        let (mut $all, mut at) = ($init, 0);
        while at < $items.len() {
            let $each = &$items[at];
            $all = $next;
            at += 1;
        }
        $all
    }};
}
use folded;

/// `$then` for each of `$items` in a const function.
macro_rules! each {
    ($items:expr, |$each:ident| $then:block) => {{
        let mut at = 0;
        while at < $items.len() {
            let $each = &$items[at];
            $then
            at += 1;
        }
    }};
}
use each;

impl Decoded {
    pub const NONE: Self = Self {
        contiguous: false,
        nested: 0,
        denies_unknown: false,
    };

    const fn beside(self, part: Self) -> Self {
        Self {
            contiguous: self.contiguous || part.contiguous,
            nested: crate::stack::deeper(self.nested, part.nested),
            denies_unknown: false,
        }
    }
}
