//! Positional structs some of whose `Option` fields are omitted when absent: a definite array's
//! element count says how many of them are present, the first ones in declaration order, and the
//! rest take their defaults. An indefinite array's count is unknown at its head, so it is refused.

use core::mem::MaybeUninit;

use super::array::{Element, child_done, element};
use super::{Begin, DecOps, Flow, State, at, desc, end, entries, expect, open, top, unnamed};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::{DecKind, Layout};
use crate::stack::Frame;
use crate::wire::Header;

pub static COUNTED: DecOps = DecOps {
    value: Begin::Header(value),
    entry,
    named: unnamed,
    child_done,
    close: super::map::close,
    drop: super::map::drop,
};

fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    _: &mut Input,
    header: Header,
) -> Result<Flow, ErrorKind> {
    use crate::stack::{INDEFINITE, Phase};
    use crate::wire::Major;

    match header.major {
        Major::Array => match entries(header)? {
            INDEFINITE => Err(ErrorKind::Unsupported),
            count => open(state, frames, Phase::Value, count),
        },
        _ => Err(ErrorKind::TypeMismatch),
    }
}

pub(super) fn entry(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    match element(state, frames, input)? {
        Element::Wait => return Ok(Flow::NeedInput),
        Element::End => return end(state, frames),
        Element::Next => {}
    }
    let frame = top(state.depth, frames)?;
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    frame.field = next_present(
        layout,
        frame.field,
        frame.remaining + u64::from(frame.seen.count_ones()) + 1,
    )
    .ok_or(ErrorKind::TypeMismatch)?;
    Ok(expect(
        state,
        kinds
            .get(usize::from(frame.field))
            .ok_or(ErrorKind::TypeMismatch)?,
        at(frame.base, layout, frame.field),
    ))
}

/// The first field from `from` that an array of `elements` holds: a field always present, or an
/// omissible one within the surplus of elements over the fields always present.
pub(super) fn next_present(layout: &Layout, from: u8, elements: u64) -> Option<u8> {
    let surplus = elements.saturating_sub(always_present(layout));
    (usize::from(from)..layout.fields.len())
        .filter_map(|field| u8::try_from(field).ok())
        .find(|&field| !layout.omissible(field) || omissible_before(layout, field) < surplus)
}

fn always_present(layout: &Layout) -> u64 {
    count(layout.fields.iter().filter(|place| !place.omit_if_absent))
}

fn omissible_before(layout: &Layout, field: u8) -> u64 {
    count(
        layout
            .fields
            .iter()
            .take(usize::from(field))
            .filter(|place| place.omit_if_absent),
    )
}

fn count<T>(items: impl Iterator<Item = T>) -> u64 {
    items.fold(0, |count, _| count + 1)
}

#[cfg(test)]
mod tests {
    use super::next_present;
    use crate::keys::{Key, field};
    use crate::schema::Layout;

    const KEYS: &[Key] = &[Key::None, Key::None, Key::None, Key::None];
    const SIG_STRUCTURE: Layout = Layout {
        names: &[],
        fields: &[
            field(KEYS, 0, 0, false),
            field(KEYS, 1, 0, true),
            field(KEYS, 2, 0, false),
            field(KEYS, 3, 0, true),
        ],
    };

    fn fields_read(elements: u64) -> impl Iterator<Item = u8> {
        core::iter::successors(next_present(&SIG_STRUCTURE, 0, elements), move |&field| {
            next_present(&SIG_STRUCTURE, field + 1, elements)
        })
        .take(usize::try_from(elements).expect("small"))
    }

    #[test]
    fn the_fields_always_present_take_the_fewest_elements() {
        assert!(fields_read(2).eq([0, 2]));
    }

    #[test]
    fn one_surplus_element_fills_the_first_omissible_field() {
        assert!(fields_read(3).eq([0, 1, 2]));
    }

    #[test]
    fn two_surplus_elements_fill_both_omissible_fields() {
        assert!(fields_read(4).eq([0, 1, 2, 3]));
    }

    #[test]
    fn an_element_past_every_field_finds_none() {
        assert_eq!(next_present(&SIG_STRUCTURE, 4, 5), None);
    }

    #[test]
    fn too_few_elements_still_read_the_fields_always_present_in_order() {
        assert!(fields_read(1).eq([0]));
    }
}
