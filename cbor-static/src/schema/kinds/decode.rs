use super::EncKind;
#[cfg(feature = "alloc")]
use crate::engine::{AllocateFn, SettleFn};
use crate::engine::{
    AppendFn, AtFn, BeginFn, DecOps, DecodeFn, FinishFn, FreshFn, StoreFn, WriteFn,
};
use crate::schema::Layout;

/// `repr(C, u8)` keeps `ops` (or a leaf's `decode`) and `drop` each at one offset in every variant,
/// and `default` at another, so the engine reads them without matching.
#[repr(C, u8)]
pub enum DecKind {
    Leaf {
        decode: DecodeFn,
        default: Option<WriteFn>,
        drop: Option<WriteFn>,
        payload: Payload,
    },
    Struct {
        ops: &'static DecOps,
        layout: &'static Layout,
        drop: Option<WriteFn>,
        kinds: &'static [&'static Self],
    },
    Enum {
        ops: &'static DecOps,
        layout: &'static Layout,
        drop: Option<WriteFn>,
        variants: &'static [DecVariant],
    },
    /// `[T; N]`: `len` elements of `elem`, `stride` bytes apart.
    Array {
        ops: &'static DecOps,
        elem: &'static Self,
        drop: Option<WriteFn>,
        len: usize,
        stride: usize,
    },
    /// `Option<T>` of a nested `T`: null writes the `default`, `None`; anything else decodes `some`
    /// into the slot, then `assemble` moves it into `Some`.
    Option {
        ops: &'static DecOps,
        default: Option<WriteFn>,
        drop: Option<WriteFn>,
        some: &'static Self,
        assemble: WriteFn,
    },
    /// A string copied into the value, chunk by chunk: `begin` writes it empty, `append` copies
    /// each segment of the payload, and `finish` checks the whole.
    Owned {
        ops: &'static DecOps,
        begin: BeginFn,
        drop: Option<WriteFn>,
        append: AppendFn,
        finish: FinishFn,
    },
    /// A sequence of up to a capacity of `elem`s, each decoded in the slot `at` gives.
    Seq {
        ops: &'static DecOps,
        begin: BeginFn,
        drop: Option<WriteFn>,
        elem: &'static Self,
        at: AtFn,
    },
    /// An item taken whole from contiguous input, and checked and written by `store`.
    Raw {
        ops: &'static DecOps,
        store: StoreFn,
        drop: Option<WriteFn>,
    },
    /// `inner`, which the self-describe tag may precede.
    Described {
        ops: &'static DecOps,
        inner: &'static Self,
        drop: Option<WriteFn>,
    },
    /// The one variant of a flattened enum that a map's entry holds, its payload `offset` bytes into
    /// the enum.
    Chosen {
        ops: &'static DecOps,
        offset: u32,
        drop: Option<WriteFn>,
        variant: &'static DecVariant,
    },
    /// A map of up to a capacity of entries of `key` and `value`, decoded through `glue`.
    Map {
        ops: &'static DecOps,
        key: &'static Self,
        drop: Option<WriteFn>,
        value: &'static Self,
        glue: &'static MapGlue,
    },
    /// `inner`, decoded into the room `allocate` makes, which `release` frees should it fail.
    #[cfg(feature = "alloc")]
    Boxed {
        ops: &'static DecOps,
        inner: &'static Self,
        drop: Option<WriteFn>,
        allocate: AllocateFn,
        release: WriteFn,
    },
}

/// How a map's entries decode in place: into a shadow sequence of `(K, V)` in the map's slot, which
/// `assemble` turns into the map once every entry is in.
pub struct MapGlue {
    /// Writes the empty shadow.
    pub begin: BeginFn,
    /// The shadow's [`AtFn`].
    pub at: AtFn,
    /// The offsets of the key and the value in an entry, and of each entry from the one before.
    pub key_at: usize,
    pub value_at: usize,
    pub stride: usize,
    pub fresh: FreshFn,
    pub drop_key: Option<WriteFn>,
    pub drop_shadow: Option<WriteFn>,
    pub assemble: WriteFn,
    /// What an ordered map's close checks the shadow with before `assemble`.
    #[cfg(feature = "alloc")]
    pub settle: Option<SettleFn>,
    /// The key's encoding, which `Strict` compares bytewise.
    pub key_encode: &'static EncKind,
}

/// Whether a leaf takes a text or byte string's payload, or no string is a value of its type.
#[derive(Clone, Copy)]
pub enum Payload {
    Refused,
    Taken,
}

#[derive(Clone, Copy)]
pub struct DecVariant {
    pub payload: Option<&'static DecKind>,
    pub assemble: WriteFn,
}

impl DecKind {
    /// This kind for a type that holds exactly the one it describes and drops through `drop`.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per kind, rebuilding it with `drop`"
    )]
    pub const fn dropped_by(&self, drop: Option<WriteFn>) -> Self {
        match *self {
            Self::Leaf {
                decode,
                default,
                payload,
                ..
            } => Self::Leaf {
                decode,
                default,
                drop,
                payload,
            },
            Self::Struct {
                ops, layout, kinds, ..
            } => Self::Struct {
                ops,
                layout,
                drop,
                kinds,
            },
            Self::Enum {
                ops,
                layout,
                variants,
                ..
            } => Self::Enum {
                ops,
                layout,
                drop,
                variants,
            },
            Self::Array {
                ops,
                elem,
                len,
                stride,
                ..
            } => Self::Array {
                ops,
                elem,
                drop,
                len,
                stride,
            },
            Self::Option {
                ops,
                default,
                some,
                assemble,
                ..
            } => Self::Option {
                ops,
                default,
                drop,
                some,
                assemble,
            },
            Self::Owned {
                ops,
                begin,
                append,
                finish,
                ..
            } => Self::Owned {
                ops,
                begin,
                drop,
                append,
                finish,
            },
            Self::Seq {
                ops,
                begin,
                elem,
                at,
                ..
            } => Self::Seq {
                ops,
                begin,
                drop,
                elem,
                at,
            },
            Self::Raw { ops, store, .. } => Self::Raw { ops, store, drop },
            Self::Described { ops, inner, .. } => Self::Described { ops, inner, drop },
            Self::Chosen {
                ops,
                offset,
                variant,
                ..
            } => Self::Chosen {
                ops,
                offset,
                drop,
                variant,
            },
            Self::Map {
                ops,
                key,
                value,
                glue,
                ..
            } => Self::Map {
                ops,
                key,
                drop,
                value,
                glue,
            },
            #[cfg(feature = "alloc")]
            Self::Boxed {
                ops,
                inner,
                allocate,
                release,
                ..
            } => Self::Boxed {
                ops,
                inner,
                drop,
                allocate,
                release,
            },
        }
    }

    /// A leaf's decoder.
    ///
    /// # Panics
    /// At compile time, for a kind that is not a leaf.
    #[must_use]
    pub const fn leaf_decode(&self) -> DecodeFn {
        match self {
            Self::Leaf { decode, .. } => *decode,
            Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => panic!("cbor-static: `range` and `literal` take a leaf"),
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => panic!("cbor-static: `range` and `literal` take a leaf"),
        }
    }

    /// This leaf, decoded by `decode` in place of its own decoder.
    ///
    /// # Panics
    /// At compile time, for a kind that is not a leaf.
    #[must_use]
    pub const fn leaf_decoded_by(&self, decode: DecodeFn) -> Self {
        match self {
            Self::Leaf {
                default,
                drop,
                payload,
                ..
            } => Self::Leaf {
                decode,
                default: *default,
                drop: *drop,
                payload: *payload,
            },
            Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => panic!("cbor-static: `range` and `literal` take a leaf"),
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => panic!("cbor-static: `range` and `literal` take a leaf"),
        }
    }

    /// `inner`, which also writes `default` where its container lacks it: an `Option` kind whose
    /// ops decode every item as `inner`.
    #[must_use]
    pub const fn defaulted(inner: &'static Self, default: WriteFn) -> Self {
        use crate::engine::{DECODE_DEFAULTED, nothing};

        Self::Option {
            ops: &DECODE_DEFAULTED,
            default: Some(default),
            drop: inner.drop_fn(),
            some: inner,
            assemble: nothing,
        }
    }

    /// A flattened sequence's kind: [`Self::defaulted`], whose default is the sequence's own empty
    /// one, which its allocator makes.
    ///
    /// # Panics
    /// At compile time, for a kind that is not a sequence.
    #[must_use]
    pub const fn repeated(inner: &'static Self) -> Self {
        match inner {
            Self::Seq { begin, .. } => Self::defaulted(inner, *begin),
            Self::Leaf { .. }
            | Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => panic!("cbor-static: a flattened field repeats a sequence"),
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => panic!("cbor-static: a flattened field repeats a sequence"),
        }
    }

    /// A `skip`ped field's kind: it decodes no item, and its container writes `default` in its
    /// place.
    #[must_use]
    pub const fn skipped(default: WriteFn, drop: Option<WriteFn>) -> Self {
        use crate::engine::dec_skipped;

        Self::Leaf {
            decode: dec_skipped,
            default: Some(default),
            drop,
            payload: Payload::Refused,
        }
    }

    /// A struct's field kinds, which a struct flattening it takes in its own.
    #[must_use]
    pub const fn kinds(&self) -> &'static [&'static Self] {
        match self {
            Self::Struct { kinds, .. } => kinds,
            Self::Leaf { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => &[],
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => &[],
        }
    }

    #[must_use]
    pub const fn layout(&self) -> Option<&'static Layout> {
        match self {
            Self::Leaf { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => None,
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => None,
            Self::Struct { layout, .. } | Self::Enum { layout, .. } => Some(layout),
        }
    }

    /// The layout of an enum's variant `index`'s payload, when it is a struct.
    #[must_use]
    pub const fn payload_layout(&self, index: usize) -> Option<&'static Layout> {
        match self {
            Self::Enum { variants, .. } if index < variants.len() => {
                match variants[index].payload {
                    Some(payload) => payload.layout(),
                    None => None,
                }
            }
            Self::Leaf { .. }
            | Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => None,
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => None,
        }
    }

    /// Whether a value of this kind keeps bytes of the chunk it was decoded from, and so needs
    /// contiguous input: the `CONTIGUOUS` of every leaf and view.
    #[must_use]
    pub const fn takes_payload(&self) -> bool {
        match self {
            Self::Leaf {
                payload: Payload::Taken,
                ..
            }
            | Self::Raw { .. } => true,
            Self::Leaf {
                payload: Payload::Refused,
                ..
            }
            | Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => false,
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => false,
        }
    }

    pub(crate) const fn drop_fn(&self) -> Option<WriteFn> {
        match self {
            Self::Leaf { drop, .. }
            | Self::Struct { drop, .. }
            | Self::Enum { drop, .. }
            | Self::Array { drop, .. }
            | Self::Option { drop, .. }
            | Self::Owned { drop, .. }
            | Self::Seq { drop, .. }
            | Self::Raw { drop, .. }
            | Self::Described { drop, .. }
            | Self::Chosen { drop, .. }
            | Self::Map { drop, .. } => *drop,
            #[cfg(feature = "alloc")]
            Self::Boxed { drop, .. } => *drop,
        }
    }

    pub(crate) const fn default_fn(&self) -> Option<WriteFn> {
        match self {
            Self::Leaf { default, .. } | Self::Option { default, .. } => *default,
            Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Owned { .. }
            | Self::Seq { .. }
            | Self::Raw { .. }
            | Self::Described { .. }
            | Self::Chosen { .. }
            | Self::Map { .. } => None,
            #[cfg(feature = "alloc")]
            Self::Boxed { .. } => None,
        }
    }
}
