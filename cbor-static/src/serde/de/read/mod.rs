#![forbid(unsafe_code)]
//! The reads under every generic method of the Deserializer, non-generic or generic over an
//! integer's width only.

pub(super) use any::{Any, Value};

mod any;
mod container;
mod scalar;
mod strings;
mod token;

/// Whose entries a map holds: any keys, or a struct's fields, whose keys are text.
#[derive(Clone, Copy, Debug)]
pub(super) enum Entries {
    Map,
    Struct,
}

/// A map as its keys are read: what remains of it, whose entries it holds, and the encoding of the
/// key before, which under Strict the next must sort after.
#[derive(Debug)]
pub(super) struct Keys<'de> {
    pub(super) remaining: Remaining,
    pub(super) entries: Entries,
    pub(super) previous: &'de [u8],
}

/// What remains of an array or map: a count of items or entries, or items until a break.
#[derive(Clone, Copy, Debug)]
pub(super) enum Remaining {
    Count(u64),
    UntilBreak,
}
