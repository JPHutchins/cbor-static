//! Enums discriminated by CBOR tag: the variant's tag head, then its payload.

use super::enums::next;
use super::{Child, EncOps, Opened, State};
use crate::stack::Frames;

pub static CBOR_TAG: EncOps = EncOps { open, next };

fn open(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    use super::opened;
    use crate::engine::push;
    use crate::error::ErrorKind;
    use crate::schema::EncKind;
    use crate::stack::Phase;

    let EncKind::Enum {
        layout,
        payloads,
        index,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let variant = unsafe { index(at) };
    match payloads.get(usize::from(variant)) {
        Some(Some(_)) => {
            state.pending.tail(layout.name_item(variant));
            push(
                frames,
                &mut state.depth,
                opened(kind, at, variant, Phase::EnumPayload),
            )
            .map(|()| None)
        }
        Some(None) => Err(ErrorKind::Unsupported),
        None => Err(ErrorKind::UnknownVariant),
    }
}
