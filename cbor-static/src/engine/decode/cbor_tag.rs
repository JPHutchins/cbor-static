//! Enums discriminated by CBOR tag (`#[cbor(cbor_tag = N)]` on each variant): the tag
//! number picks the variant, whose payload is the tagged item.

use super::enums::assembled;
use super::option::holding_nothing;
use super::{Begin, DecOps, State, Stepped};
use crate::engine::input::Input;
use crate::stack::Frames;
use crate::wire::Header;

pub static CBOR_TAG: DecOps = holding_nothing(Begin::Header(value), assembled);

fn value(state: &mut State, frames: &mut Frames, _: &mut Input, header: Header) -> Stepped {
    use super::map::item_index;
    use super::{at, expect, open, top};
    use crate::error::ErrorKind;
    use crate::schema::DecKind;
    use crate::stack::Phase;
    use crate::wire::Major;

    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    if header.major != Major::Tag {
        return Err(ErrorKind::TypeMismatch);
    }
    let variant = item_index(layout, header).ok_or(ErrorKind::UnexpectedTag)?;
    let dst = state.target.dst;
    open(state, frames, Phase::EnumPayload, 0)?;
    top(state.depth, frames)?.field = variant;
    Ok(expect(
        state,
        variants
            .get(usize::from(variant))
            .and_then(|entry| entry.payload)
            .ok_or(ErrorKind::Unsupported)?,
        at(dst, layout, variant),
    ))
}
