//! An `other` field's captured entries under `#[cbor(max_len = N)]`: refused, and the encoding
//! stopped, when there are more than `N`, else written as [`super::entries`] writes them.

use super::entries::next;
use super::{Child, EncOps, Opened, State};
use crate::stack::Frames;

pub struct Within<const N: usize>;

impl<const N: usize> Within<N> {
    pub const ENTRIES: EncOps = EncOps {
        open: open_within::<N>,
        next,
    };
}

fn open_within<const N: usize>(
    state: &mut State,
    frames: &mut Frames,
    Child { kind, at }: Child,
) -> Opened {
    use super::entries::open;
    use super::stopped::stop;
    use crate::error::ErrorKind;
    use crate::schema::EncKind;

    let EncKind::Seq { view, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    if unsafe { view(at) }.1 > N {
        Err(stop(state, &ErrorKind::LimitExceeded))
    } else {
        open(state, frames, Child { kind, at })
    }
}
