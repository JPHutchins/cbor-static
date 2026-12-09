//! Integer-indexed enums (`#[cbor(index)]`, D-10a): a unit variant is its discriminant alone, any
//! other `[discriminant, payload]`, or for a positional variant `[discriminant, fields...]`. The
//! initial byte tells a unit variant apart, and the layout holds each discriminant pre-encoded,
//! matched in any encoding.

use core::mem::MaybeUninit;

use super::array::{Element, element};
use super::enums::{child_done, close, drop};
use super::{
    Begin, DecOps, Entry, Flow, State, at, desc, end, entries, expect, next_entry, open, ops, top,
    unnamed,
};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::{DecKind, DecVariant, Layout};
use crate::stack::{Frame, INDEFINITE, Phase};
use crate::wire::{Header, INDEFINITE as INDEFINITE_INFO, Major};

pub static INDEX: DecOps = DecOps {
    value: Begin::Header(value),
    entry,
    named: unnamed,
    child_done,
    close,
    drop,
};

fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    _: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    match header.major {
        Major::Uint | Major::Nint => unit(state, frames, header),
        Major::Array => open(state, frames, Phase::EnumName, entries(header)?),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// A bare discriminant, which only a unit variant is.
fn unit(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    header: Header,
) -> Result<Flow, ErrorKind> {
    use super::complete;

    let DecKind::Enum {
        layout, variants, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    match variant(layout, variants, header)? {
        (
            _,
            DecVariant {
                payload: None,
                assemble,
            },
        ) => {
            unsafe { assemble(state.target.dst) };
            complete(state, frames).map(|()| Flow::Continue)
        }
        (
            _,
            DecVariant {
                payload: Some(_), ..
            },
        ) => Err(ErrorKind::TypeMismatch),
    }
}

fn entry(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    match top(state.depth, frames)?.phase {
        Phase::EnumName => match next_entry(state, frames, input)? {
            Entry::Wait => Ok(Flow::NeedInput),
            Entry::Item(header) if matches!(header.major, Major::Uint | Major::Nint) => {
                select(state, frames, header)
            }
            Entry::Item(_) | Entry::End => Err(ErrorKind::TypeMismatch),
        },
        Phase::EnumPayload => match element(state, frames, input)? {
            Element::Wait => Ok(Flow::NeedInput),
            Element::Next => payload(state, frames),
            Element::End => Err(ErrorKind::TypeMismatch),
        },
        _ => match element(state, frames, input)? {
            Element::Wait => Ok(Flow::NeedInput),
            Element::End => end(state, frames),
            Element::Next => Err(ErrorKind::TypeMismatch),
        },
    }
}

/// Takes the discriminant that opens the array, which only a variant with a payload has.
fn select(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    header: Header,
) -> Result<Flow, ErrorKind> {
    let frame = top(state.depth, frames)?;
    let DecKind::Enum {
        layout, variants, ..
    } = desc(frame)
    else {
        return Err(ErrorKind::Unsupported);
    };
    match variant(layout, variants, header)? {
        (_, DecVariant { payload: None, .. }) => Err(ErrorKind::TypeMismatch),
        (
            index,
            DecVariant {
                payload: Some(_), ..
            },
        ) => {
            frame.field = index;
            frame.phase = Phase::EnumPayload;
            Ok(Flow::Continue)
        }
    }
}

/// The variant whose discriminant `header` holds, and its position.
fn variant(
    layout: &Layout,
    variants: &'static [DecVariant],
    header: Header,
) -> Result<(u8, &'static DecVariant), ErrorKind> {
    use super::map::item_index;

    item_index(layout, header)
        .and_then(|index| Some((index, variants.get(usize::from(index))?)))
        .ok_or(ErrorKind::UnknownVariant)
}

fn payload(state: &mut State, frames: &mut [MaybeUninit<Frame>]) -> Result<Flow, ErrorKind> {
    let frame = top(state.depth, frames)?;
    let DecKind::Enum {
        layout, variants, ..
    } = desc(frame)
    else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(
        state,
        variants
            .get(usize::from(frame.field))
            .and_then(|variant| variant.payload)
            .ok_or(ErrorKind::Unsupported)?,
        at(frame.base, layout, frame.field),
    ))
}

pub static INDEX_POSITIONAL: DecOps = DecOps {
    value: Begin::Header(value),
    entry: positional_entry,
    named: unnamed,
    child_done,
    close,
    drop,
};

/// The index entry step, save that a positional variant's payload takes the rest of the array.
fn positional_entry(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    let frame = top(state.depth, frames)?;
    match (frame.phase, desc(frame).layout()) {
        (Phase::EnumPayload, Some(layout)) if layout.positional(frame.field) => {
            spliced(state, frames, input)
        }
        _ => entry(state, frames, input),
    }
}

/// Hands a positional variant's payload the rest of the index array, as if its head were the
/// payload's own.
fn spliced(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    let frame = top(state.depth, frames)?;
    let DecKind::Enum {
        layout, variants, ..
    } = desc(frame)
    else {
        return Err(ErrorKind::Unsupported);
    };
    let payload = variants
        .get(usize::from(frame.field))
        .and_then(|variant| variant.payload)
        .ok_or(ErrorKind::Unsupported)?;
    let rest = core::mem::replace(&mut frame.remaining, 0);
    expect(state, payload, at(frame.base, layout, frame.field));
    match ops(payload)?.value {
        Begin::Header(on_header) => on_header(state, frames, input, rest_head(rest)),
        Begin::Peek(_) => Err(ErrorKind::Unsupported),
    }
}

const fn rest_head(rest: u64) -> Header {
    Header {
        major: Major::Array,
        info: if rest == INDEFINITE {
            INDEFINITE_INFO
        } else {
            27
        },
        arg: rest,
    }
}

#[cfg(test)]
mod tests {
    use super::{entries, rest_head};
    use crate::keys::{Key, field};
    use crate::schema::Layout;
    use crate::stack::INDEFINITE;

    #[test]
    fn the_rest_of_a_definite_array_is_as_many_elements() {
        assert_eq!(entries(rest_head(3)), Ok(3));
        assert_eq!(entries(rest_head(0)), Ok(0));
    }

    #[test]
    fn the_rest_of_an_indefinite_array_is_indefinite() {
        assert!(rest_head(INDEFINITE).indefinite());
        assert_eq!(entries(rest_head(INDEFINITE)), Ok(INDEFINITE));
    }

    #[test]
    fn an_enum_layout_marks_its_positional_variants() {
        const KEYS: &[Key] = &[Key::Int(0), Key::Int(1)];
        const VARIANTS: Layout = Layout {
            names: &[],
            fields: &[field(KEYS, 0, 0, false), field(KEYS, 1, 0, true)],
        };
        assert!(!VARIANTS.positional(0));
        assert!(VARIANTS.positional(1));
        assert!(!VARIANTS.positional(2));
    }
}
