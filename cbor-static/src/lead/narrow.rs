//! A lead as an untagged enum's layout stores it when one tag number at most tells its variants
//! apart: the classes, and either one tag number or any.

use crate::wire::Major;

pub const UINT: u16 = 1 << Major::Uint as u8;
pub const NINT: u16 = 1 << Major::Nint as u8;
pub const BYTES: u16 = 1 << Major::Bytes as u8;
pub const TEXT: u16 = 1 << Major::Text as u8;
pub const ARRAY: u16 = 1 << Major::Array as u8;
pub const MAP: u16 = 1 << Major::Map as u8;
pub const TAG: u16 = 1 << Major::Tag as u8;
pub const BOOL: u16 = 1 << 7;
pub const NULL_CLASS: u16 = 1 << 8;
pub const FLOAT: u16 = 1 << 9;
pub const OTHER_SIMPLE: u16 = 1 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Narrow {
    pub(super) classes: u16,
    tag: Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Any,
    Only(u64),
}

impl Narrow {
    pub const NONE: Self = Self::class(0);
    /// The bytes [`Narrow::to_le_bytes`] writes.
    pub const ENCODED_LEN: usize = 11;

    const fn class(classes: u16) -> Self {
        Self {
            classes,
            tag: Tag::Any,
        }
    }

    /// The classes `classes`, with tag number `only` when there is one.
    pub(super) const fn new(classes: u16, only: Option<u64>) -> Self {
        Self {
            classes,
            tag: match only {
                Some(number) => Tag::Only(number),
                None => Tag::Any,
            },
        }
    }

    /// The tag `number`, and no other.
    #[must_use]
    pub const fn tagged(number: u64) -> Self {
        Self {
            tag: Tag::Only(number),
            ..Self::class(TAG)
        }
    }

    /// The class of an item starting with `initial`, any tag number included.
    #[must_use]
    pub const fn of(initial: u8) -> Self {
        use crate::wire::{NULL, float};

        match (initial >> 5, initial & 0x1f) {
            (7, 20 | 21) => Self::class(BOOL),
            (7, NULL) => Self::class(NULL_CLASS),
            (7, float::HALF | float::SINGLE | float::DOUBLE) => Self::class(FLOAT),
            (7, _) => Self::class(OTHER_SIMPLE),
            (major, _) => Self::class(1 << major),
        }
    }

    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.classes & other.classes & !TAG != 0
            || (self.has_tag()
                && other.has_tag()
                && !matches!((self.tag, other.tag), (Tag::Only(a), Tag::Only(b)) if a != b))
    }

    const fn has_tag(self) -> bool {
        self.classes & TAG != 0
    }

    /// The classes as two little-endian bytes, then 1 and the tag number as eight little-endian
    /// bytes for one tag, or nine zeros for any.
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; Self::ENCODED_LEN] {
        let [low, high] = self.classes.to_le_bytes();
        let (only, [t0, t1, t2, t3, t4, t5, t6, t7]) = match self.tag {
            Tag::Any => (0, [0; 8]),
            Tag::Only(number) => (1, number.to_le_bytes()),
        };
        [low, high, only, t0, t1, t2, t3, t4, t5, t6, t7]
    }

    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; Self::ENCODED_LEN]) -> Self {
        let [low, high, only, t0, t1, t2, t3, t4, t5, t6, t7] = bytes;
        Self {
            classes: u16::from_le_bytes([low, high]),
            tag: match only {
                0 => Tag::Any,
                _ => Tag::Only(u64::from_le_bytes([t0, t1, t2, t3, t4, t5, t6, t7])),
            },
        }
    }
}
