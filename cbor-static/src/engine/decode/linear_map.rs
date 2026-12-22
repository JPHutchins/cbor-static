//! A map of entries (heapless `LinearMap` or alloc `BTreeMap`). Its entries decode in place into a
//! shadow sequence of `(K, V)` held in the map's own slot, since the map exposes no storage of its
//! own, and the shadow becomes the map when the map closes. The frame's `seen` counts whole
//! entries; its phase says whether entry `seen`'s key or value comes next.

use super::array::{Element, element};
use super::seq::{commit, index, slot};
use super::{
    After, Begin, DecOps, Flow, State, Stepped, desc, end, entries, expect, open, top, unnamed,
};
use crate::engine::input::Input;
use crate::engine::limited::{Bound, Unbounded};
use crate::error::ErrorKind;
use crate::schema::{DecKind, MapGlue};
use crate::stack::{Frame, Frames, Phase};
use crate::wire::{Header, Major};

#[cfg(feature = "heapless")]
pub static LINEAR_MAP: DecOps = ops::<false, 0, Unbounded>();
#[cfg(feature = "alloc")]
pub static BTREE_MAP: DecOps = ops::<true, 0, Unbounded>();

/// A map of `MIN` to `MAX` entries, whose slots are reserved as they are needed when `HEAP`.
pub const fn ops<const HEAP: bool, const MIN: usize, MAX: Bound>() -> DecOps {
    DecOps {
        value: Begin::Header(if MAX::MOST.is_none() {
            value
        } else {
            value_within::<MAX>
        }),
        entry: if !HEAP && MIN == 0 && MAX::MOST.is_none() {
            entry
        } else {
            entry_within::<HEAP, MIN, MAX>
        },
        named: unnamed,
        child_done,
        close: close::<HEAP>,
        drop,
    }
}

fn value_within<MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
    header: Header,
) -> Stepped {
    use crate::engine::limited::fits;

    fits::<MAX>(header, Major::Map)?;
    value(state, frames, input, header)
}

fn entry_within<const HEAP: bool, const MIN: usize, MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
) -> Stepped {
    use super::seq::bounded;

    bounded::<HEAP, MIN, MAX>(state, frames, input, entry)
}

fn value(state: &mut State, frames: &mut Frames, _: &mut Input, header: Header) -> Stepped {
    let DecKind::Map { glue, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    match header.major {
        Major::Map => {
            unsafe { (glue.begin)(state.target.dst) };
            open(state, frames, Phase::Key, entries(header)?)
        }
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// A key, counted against the map's length; or, once that key is complete and differs from every
/// earlier one, its value.
fn entry(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    if top(state.depth, frames)?.phase == Phase::Value {
        let frame = top(state.depth, frames)?;
        let (base, seen) = (frame.base, frame.seen);
        let DecKind::Map { value, glue, .. } = desc(frame) else {
            return Err(ErrorKind::Unsupported);
        };
        let entry = slot(glue.at, base, seen)?;
        distinct(state, frames, glue, base, entry, seen)?;
        return Ok(expect(state, value, entry.wrapping_add(glue.value_at)));
    }
    match element(state, frames, input)? {
        Element::Wait => return Ok(Flow::NeedInput),
        Element::End => return end(state, frames),
        Element::Next => {}
    }
    let frame = top(state.depth, frames)?;
    let DecKind::Map { key, glue, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(
        state,
        key,
        slot(glue.at, frame.base, frame.seen)?.wrapping_add(glue.key_at),
    ))
}

/// Whether the key of entry `seen`, at `entry`, may join the map: under `Strict`, when its encoding
/// sorts after the previous key's, which makes it unique too; otherwise, when it equals no
/// earlier key.
fn distinct(
    state: &State,
    frames: &mut Frames,
    glue: &MapGlue,
    base: *mut u8,
    entry: *mut u8,
    seen: u64,
) -> Result<(), ErrorKind> {
    match state.strict {
        Some(strict) if seen > 0 => (strict.keys)(
            glue.key_encode,
            entry.wrapping_sub(glue.stride).wrapping_add(glue.key_at),
            entry.wrapping_add(glue.key_at),
            frames
                .get_mut(usize::from(state.depth)..)
                .unwrap_or(&mut []),
        ),
        Some(_) => Ok(()),
        None if unsafe { (glue.fresh)(base, index(seen)) } => Ok(()),
        None => Err(ErrorKind::DuplicateKey),
    }
}

fn child_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    let DecKind::Map { glue, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    if frame.phase == Phase::Value {
        commit(frame, glue.at);
        frame.phase = Phase::Key;
    } else {
        frame.phase = Phase::Value;
    }
    Ok(After::Entry)
}

/// Builds the map from its shadow. An ordered one is sorted first, and refused when two keys are
/// equal, so a duplicate is reported at the map's end.
fn close<const HEAP: bool>(frame: &mut Frame) -> Result<(), ErrorKind> {
    let DecKind::Map { glue, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    #[cfg(feature = "alloc")]
    if HEAP {
        unsafe { glue.settle.ok_or(ErrorKind::Unsupported)?(frame.base) }?;
    }
    unsafe { (glue.assemble)(frame.base) };
    Ok(())
}

/// Drops the entries committed so far, and a complete key whose value was still to come.
fn drop(frame: &Frame) {
    let DecKind::Map { glue, .. } = desc(frame) else {
        return;
    };
    if frame.phase == Phase::Value
        && let Some(drop_key) = glue.drop_key
    {
        unsafe { drop_key((glue.at)(frame.base, index(frame.seen)).wrapping_add(glue.key_at)) };
    }
    if let Some(drop_shadow) = glue.drop_shadow {
        unsafe { drop_shadow(frame.base) };
    }
}
