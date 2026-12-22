#[cfg(feature = "alloc")]
use crate::engine::AfterFn;
use crate::engine::{
    AbsentFn, EncOps, EncodeFn, EntryFn, FieldPtrFn, IndexFn, LenFn, SomeFn, ViewFn,
};
use crate::schema::Layout;

/// `repr(C, u8)` keeps `ops` (and a leaf's `encode`) at one offset in every variant, and `absent`
/// at another, so the engine reads them without matching.
#[repr(C, u8)]
pub enum EncKind {
    Leaf {
        encode: EncodeFn,
        absent: Option<AbsentFn>,
    },
    Struct {
        ops: &'static EncOps,
        layout: &'static Layout,
        kinds: &'static [&'static EncKind],
        field_ptr: Option<FieldPtrFn>,
    },
    Enum {
        ops: &'static EncOps,
        layout: &'static Layout,
        payloads: &'static [Option<&'static EncKind>],
        index: IndexFn,
        field_ptr: Option<FieldPtrFn>,
    },
    /// `[T; N]`: `len` elements of `elem`, `stride` bytes apart.
    Array {
        ops: &'static EncOps,
        elem: &'static EncKind,
        len: usize,
        stride: usize,
    },
    /// `Option<T>` of a nested `T`: `None` is null, `Some` is its payload.
    Option {
        ops: &'static EncOps,
        absent: Option<AbsentFn>,
        some: &'static EncKind,
        some_ptr: SomeFn,
    },
    /// [`crate::Chunks`]: a string its ops write chunk by chunk.
    Chunks { ops: &'static EncOps },
    /// A sequence of `elem`s, `stride` bytes apart, that `view` finds.
    Seq {
        ops: &'static EncOps,
        elem: &'static EncKind,
        stride: usize,
        view: ViewFn,
    },
    /// `inner` wrapped in the CBOR tag `tag`.
    Tagged {
        ops: &'static EncOps,
        inner: &'static EncKind,
        tag: &'static u64,
    },
    /// A map of `len` entries of `key` and `value`, each found by `entry`.
    Map {
        ops: &'static EncOps,
        key: &'static EncKind,
        value: &'static EncKind,
        len: LenFn,
        entry: EntryFn,
    },
    /// What a deterministic `Map`'s frame encodes in place of each key: its ops pick the key.
    Select { ops: &'static EncOps },
    /// A `Map` whose entries `after` also finds in order, each from the key before it.
    #[cfg(feature = "alloc")]
    Ordered {
        ops: &'static EncOps,
        key: &'static EncKind,
        value: &'static EncKind,
        len: LenFn,
        entry: EntryFn,
        after: AfterFn,
    },
}

impl EncKind {
    /// A struct's field kinds, which a struct flattening it takes in its own.
    #[must_use]
    pub const fn kinds(&self) -> &'static [&'static Self] {
        match self {
            Self::Struct { kinds, .. } => kinds,
            Self::Leaf { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Chunks { .. }
            | Self::Seq { .. }
            | Self::Tagged { .. }
            | Self::Map { .. }
            | Self::Select { .. } => &[],
            #[cfg(feature = "alloc")]
            Self::Ordered { .. } => &[],
        }
    }

    #[must_use]
    pub const fn layout(&self) -> Option<&'static Layout> {
        match self {
            Self::Struct { layout, .. } | Self::Enum { layout, .. } => Some(layout),
            Self::Leaf { .. }
            | Self::Array { .. }
            | Self::Option { .. }
            | Self::Chunks { .. }
            | Self::Seq { .. }
            | Self::Tagged { .. }
            | Self::Map { .. }
            | Self::Select { .. } => None,
            #[cfg(feature = "alloc")]
            Self::Ordered { .. } => None,
        }
    }

    /// The layout of an enum's variant `index`'s payload, when it is a struct.
    #[must_use]
    pub const fn payload_layout(&self, index: usize) -> Option<&'static Layout> {
        match self {
            Self::Enum { payloads, .. } if index < payloads.len() => match payloads[index] {
                Some(payload) => payload.layout(),
                None => None,
            },
            _ => None,
        }
    }

    /// `inner`, behind the check `limited` makes of a `#[cbor(max_len = N)]` field's
    /// value: an `Option` kind whose ops encode the value as `inner`, or fail, and which is absent
    /// where `inner` is.
    #[must_use]
    pub const fn limited(inner: &'static Self, limited: SomeFn) -> Self {
        use crate::engine::ENCODE_LIMITED;

        Self::Option {
            ops: &ENCODE_LIMITED,
            absent: inner.absent(),
            some: inner,
            some_ptr: limited,
        }
    }

    /// `inner`, behind the check `admitted` makes of a `range` or `literal` field's value: as
    /// [`EncKind::limited`], refusing with `OutOfRange`.
    #[must_use]
    pub const fn admitted(inner: &'static Self, admitted: SomeFn) -> Self {
        use crate::engine::ENCODE_ADMITTED;

        Self::Option {
            ops: &ENCODE_ADMITTED,
            absent: inner.absent(),
            some: inner,
            some_ptr: admitted,
        }
    }

    const fn absent(&self) -> Option<AbsentFn> {
        match self {
            Self::Leaf { absent, .. } | Self::Option { absent, .. } => *absent,
            Self::Struct { .. }
            | Self::Enum { .. }
            | Self::Array { .. }
            | Self::Chunks { .. }
            | Self::Seq { .. }
            | Self::Tagged { .. }
            | Self::Map { .. }
            | Self::Select { .. } => None,
            #[cfg(feature = "alloc")]
            Self::Ordered { .. } => None,
        }
    }
}
