//! What a default build's error becomes under the feature `lean-errors`, so a test pins both.

use cbor_static::ErrorKind;

pub const fn field(index: u16) -> u16 {
    if cfg!(feature = "lean-errors") {
        0
    } else {
        index
    }
}

pub const fn break_where(kind: ErrorKind) -> ErrorKind {
    if cfg!(feature = "lean-errors") {
        kind
    } else {
        ErrorKind::NotWellFormed
    }
}
