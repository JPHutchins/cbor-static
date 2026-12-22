//! `#[cbor(sequence)]` structs: the array form's fields, written as consecutive items with no head.
//! Trailing absent `Option`s are left out as an array's are, and so are absent omissible fields
//! wherever they are, which the next item's head tells a decoder.

use super::array::{Head, ops};
use super::{EncOps, State};
use crate::error::ErrorKind;
use crate::stack::Frames;

pub static SEQUENCE: EncOps = ops::<NoHead, false>();
pub static SEQUENCE_HEADED: EncOps = ops::<NoHead, true>();

struct NoHead;

impl Head for NoHead {
    const COUNTS: bool = false;

    fn write(_: &mut State, _: &mut Frames, _: u64) -> Result<(), ErrorKind> {
        Ok(())
    }
}
