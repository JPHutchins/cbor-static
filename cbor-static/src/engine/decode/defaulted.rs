//! A field that `default` or `default = "path"` fills when its container lacks it:
//! its type's own kind, behind one that only adds the default, so the field decodes as its type
//! does and a type without such fields links none of this.

use super::option::holding_nothing;
use super::owned::never_a_parent;
use super::{Begin, DecOps, State, Stepped};
use crate::stack::Frames;

pub static DEFAULTED: DecOps = holding_nothing(Begin::Peek(value), never_a_parent);

fn value(state: &mut State, _: &mut Frames, _: u8) -> Stepped {
    use super::expect;
    use crate::error::ErrorKind;
    use crate::schema::DecKind;

    let DecKind::Option { some, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(state, some, state.target.dst))
}
