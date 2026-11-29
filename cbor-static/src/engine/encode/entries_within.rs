//! An `other` field's captured entries under `#[cbor(max_len = N)]`: refused, and the encoding
//! stopped, when there are more than `N`, else written as [`super::entries`] writes them.

use core::mem::MaybeUninit;

use super::entries::{next, open};
use super::{Child, EncOps, State};
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::Frame;

pub struct Within<const N: usize>;

impl<const N: usize> Within<N> {
    pub const ENTRIES: EncOps = EncOps {
        open: open_within::<N>,
        next,
    };
}

fn open_within<const N: usize>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    use super::stopped::stop;

    let EncKind::Seq { view, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    if unsafe { view(at) }.1 > N {
        Err(stop(state, &ErrorKind::LimitExceeded))
    } else {
        open(state, frames, kind, at)
    }
}
