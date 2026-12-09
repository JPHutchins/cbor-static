#![forbid(unsafe_code)]
//! What `flatten` concatenates at compile time (R-127, Q34): a flattened struct's entries join its
//! parent's layout and kinds. Their values come from the child's own descriptors, which the codec
//! traits vouch for; this module gives only the shapes of the arrays they are copied into, so that
//! a generic child needs no length the compiler cannot name.

use crate::engine::{filled, offset, set};
use crate::schema::{FieldLayout, Layout};

/// Storage of `LEN` values of `X`, laid out as `[X; LEN]`: an array, or two storages side by side.
/// Sealed, since the engine reads every one as that array.
pub trait Storage<X>: Copy + sealed::Storage {
    const LEN: usize;
}

impl<X: Copy, const N: usize> Storage<X> for [X; N] {
    const LEN: usize = N;
}

/// Two storages side by side, which `repr(C)` lays out as one array.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Concat<A, B>(A, B);

impl<X, A: Storage<X>, B: Storage<X>> Storage<X> for Concat<A, B> {
    const LEN: usize = A::LEN + B::LEN;
}

/// A map-form struct's entries, or a keyed enum's variants, which a struct flattening it takes as
/// its own: the storage of one value per entry, its flattened children's included, and of its
/// pre-encoded names. The derive implements it in each direction it derives.
#[diagnostic::on_unimplemented(
    message = "cbor-static: `{Self}` is not a map-form struct, nor an externally tagged or `index` enum whose every variant is one key and one value, so a map-form struct cannot flatten it",
    label = "flattened here"
)]
pub trait Flat<Direction> {
    type Entries<X: Copy + 'static>: Storage<X> + 'static;
    type Names: Storage<u8> + 'static;
}

/// An enum whose variants a map can flatten, each keyed by its own name or index: one the derive
/// gives a [`Choice`] in `Direction`. An `Option` of it flattens as the same variants, none of them
/// present when it is `None`.
pub trait Keyed<Direction>: Flat<Direction> {}

impl<Direction, E: Keyed<Direction>> Flat<Direction> for Option<E> {
    type Entries<X: Copy + 'static> = E::Entries<X>;
    type Names = E::Names;
}

/// A keyed enum's variants as entries of the map that flattens it: their layout, whose offsets are
/// the enum's own and whose entries may be absent, and one kind per variant for the enum itself and
/// for an `Option` of it, `K` being the direction's kind.
pub struct Choice<K: 'static> {
    pub layout: &'static Layout,
    pub variants: &'static [&'static K],
    pub optional: &'static [&'static K],
}

impl<K> Clone for Choice<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Choice<K> {}

impl<K> Choice<K> {
    /// The choice an `Option` of the enum `choice` describes makes, flattened.
    #[must_use]
    pub const fn optional(choice: Option<Self>) -> Option<Self> {
        match choice {
            Some(Self {
                layout, optional, ..
            }) if !optional.is_empty() => Some(Self {
                layout,
                variants: optional,
                optional: &[],
            }),
            Some(_) | None => None,
        }
    }

    /// A flattened field's entries' kinds: a choice's variants, else its struct's `kinds`.
    #[must_use]
    pub const fn kinds(
        choice: Option<Self>,
        kinds: &'static [&'static K],
    ) -> &'static [&'static K] {
        match choice {
            Some(Self { variants, .. }) => variants,
            None => kinds,
        }
    }

    /// A flattened field's layout: a choice's, else its struct's `layout`.
    ///
    /// # Panics
    /// At compile time, when the field is neither.
    #[must_use]
    pub const fn layout(choice: Option<Self>, layout: Option<&'static Layout>) -> &'static Layout {
        match choice {
            Some(Self { layout, .. }) => layout,
            None => flattened(layout),
        }
    }

    /// How many entries a flattened field writes at most: one of a choice's, else its struct's
    /// `entries`.
    #[must_use]
    pub const fn entries(choice: Option<Self>, entries: usize) -> usize {
        match choice {
            Some(_) => 1,
            None => entries,
        }
    }
}

/// A keyed enum's `layout` as its [`Choice`]'s: every entry at the enum's own offset, and absent
/// unless its variant is the one chosen.
///
/// ```
/// use cbor_static::__private::{Key, Layout, chosen_fields, field, names, names_len};
///
/// const KEYS: &[Key] = &[Key::Int(5), Key::Int(6)];
/// const NAMES: [u8; names_len(KEYS)] = names(KEYS);
/// const ENUM: Layout = Layout { names: &NAMES, fields: &[field(KEYS, 0, 4, false), field(KEYS, 1, 8, false)] };
/// let fields = chosen_fields::<2>(&ENUM);
/// assert_eq!(fields.map(|place| (place.offset, place.omit_if_absent)), [(0, true), (0, true)]);
/// assert_eq!(fields.map(|place| place.name_at), [ENUM.fields[0].name_at, ENUM.fields[1].name_at]);
/// ```
///
/// # Panics
/// At compile time, when `layout` holds other than `N` entries.
#[must_use]
pub const fn chosen_fields<const N: usize>(layout: &Layout) -> [FieldLayout; N] {
    assert!(
        layout.fields.len() == N,
        "cbor-static: a choice has an entry per variant"
    );
    let mut fields = [FieldLayout {
        offset: 0,
        name_at: 0,
        name_len: 0,
        omit_if_absent: true,
    }; N];
    let mut field = 0;
    while field < N {
        fields[field] = FieldLayout {
            offset: 0,
            omit_if_absent: true,
            ..layout.fields[field]
        };
        field += 1;
    }
    fields
}

/// An array-form struct's elements, which an array-form struct flattening it splices into its own:
/// the storage of one value per element, its flattened children's included, whether its element
/// count decides its omissible `Option`s, and whether it has a `skip`ped field, which would sit
/// among its parent's elements. The derive implements it in each direction it derives.
#[diagnostic::on_unimplemented(
    message = "cbor-static: `{Self}` is not an array-form struct, so an array-form struct cannot flatten it",
    label = "flattened here"
)]
pub trait ArrayForm<Direction> {
    type Entries<X: Copy + 'static>: Storage<X> + 'static;
    const COUNTED: bool;
    const SKIPS: bool;
}

/// A run of a flattening struct's entries, in declaration order: one of its own, placed in its own
/// names, or a flattened field's, whose struct is at this offset and whose names follow.
#[derive(Clone, Copy)]
pub enum Run {
    Own(FieldLayout),
    Flattened(&'static Layout, usize),
}

/// The entries of `runs`, a flattened field's names placed after `own_names` bytes of the struct's
/// own and the names of the flattened fields before it.
///
/// # Panics
/// At compile time, when the runs do not fill `S`, or the names outgrow 64 KiB.
#[must_use]
pub const fn entries<S: Storage<FieldLayout>>(own_names: usize, runs: &[Run]) -> S {
    let mut out: S = filled(FieldLayout {
        offset: 0,
        name_at: 0,
        name_len: 0,
        omit_if_absent: false,
    });
    let (mut run, mut at, mut names) = (0, 0, own_names);
    while run < runs.len() {
        match runs[run] {
            Run::Own(place) => {
                set(&mut out, at, place);
                at += 1;
            }
            Run::Flattened(layout, base) => {
                let mut each = 0;
                while each < layout.fields.len() {
                    let place = layout.fields[each];
                    let name_at = place.name_at as usize + names;
                    assert!(
                        name_at <= u16::MAX as usize,
                        "cbor-static: names exceed 64 KiB"
                    );
                    set(
                        &mut out,
                        at,
                        FieldLayout {
                            offset: offset(place.offset as usize + base),
                            #[expect(clippy::cast_possible_truncation, reason = "asserted above")]
                            name_at: name_at as u16,
                            ..place
                        },
                    );
                    (each, at) = (each + 1, at + 1);
                }
                names += layout.names.len();
            }
        }
        run += 1;
    }
    assert!(
        at == S::LEN,
        "cbor-static: fewer entries than their storage"
    );
    out
}

/// A flattened field's layout: its type's, which `Flat` already requires to be a map-form struct.
///
/// # Panics
/// At compile time, for a descriptor without a layout.
#[must_use]
pub const fn flattened(layout: Option<&'static Layout>) -> &'static Layout {
    match layout {
        Some(layout) => layout,
        None => panic!("cbor-static: a flattened field must be a map-form struct"),
    }
}

#[must_use]
pub const fn holds_omissible(layout: &Layout) -> bool {
    let mut field = 0;
    while field < layout.fields.len() {
        if layout.fields[field].omit_if_absent {
            return true;
        }
        field += 1;
    }
    false
}

/// Whether any of `layout`'s fields is always written: what keeps a sequence's encoding from being
/// empty input, which no decoder reads.
///
/// ```
/// use cbor_static::__private::{Key, Layout, field, holds_written};
///
/// const KEYS: &[Key] = &[Key::None, Key::None];
/// const OMITTED: Layout = Layout { names: &[], fields: &[field(KEYS, 0, 0, true)] };
/// const WRITTEN: Layout = Layout {
///     names: &[],
///     fields: &[field(KEYS, 0, 0, true), field(KEYS, 1, 1, false)],
/// };
/// assert!(!holds_written(&OMITTED));
/// assert!(holds_written(&WRITTEN));
/// assert!(!holds_written(&Layout { names: &[], fields: &[] }));
/// ```
#[must_use]
pub const fn holds_written(layout: &Layout) -> bool {
    let mut field = 0;
    while field < layout.fields.len() {
        if !layout.fields[field].omit_if_absent {
            return true;
        }
        field += 1;
    }
    false
}

/// `fields`, each omissible as `omissible` says: an `array` struct's layout as a group, whose only
/// omissible fields are those the next item's head decides.
///
/// ```
/// use cbor_static::__private::{Key, field, regrouped};
///
/// const KEYS: &[Key] = &[Key::None, Key::None];
/// const FIELDS: [cbor_static::__private::FieldLayout; 2] = regrouped(&[field(KEYS, 0, 0, true), field(KEYS, 1, 8, false)], [false, true]);
/// assert_eq!(FIELDS.map(|place| (place.offset, place.omit_if_absent)), [(0, false), (8, true)]);
/// ```
///
/// # Panics
/// At compile time, when `fields` holds other than `N` fields.
#[must_use]
pub const fn regrouped<const N: usize>(
    fields: &[FieldLayout],
    omissible: [bool; N],
) -> [FieldLayout; N] {
    assert!(
        fields.len() == N,
        "cbor-static: a group regroups each of its fields"
    );
    let mut regrouped = [FieldLayout {
        offset: 0,
        name_at: 0,
        name_len: 0,
        omit_if_absent: false,
    }; N];
    let mut field = 0;
    while field < N {
        regrouped[field] = FieldLayout {
            omit_if_absent: omissible[field],
            ..fields[field]
        };
        field += 1;
    }
    regrouped
}

mod sealed {
    pub trait Storage {}

    impl<X, const N: usize> Storage for [X; N] {}
    impl<A, B> Storage for super::Concat<A, B> {}
}

#[cfg(test)]
mod tests {
    use super::{Run, entries};
    use crate::engine::gathered;
    use crate::keys::{Key, field, names, names_len};
    use crate::schema::{FieldLayout, Layout};

    const CHILD_KEYS: &[Key] = &[Key::Text("x"), Key::Int(-1)];
    const CHILD_NAMES: [u8; names_len(CHILD_KEYS)] = names(CHILD_KEYS);
    const CHILD: Layout = Layout {
        names: &CHILD_NAMES,
        fields: &[
            field(CHILD_KEYS, 0, 2, false),
            field(CHILD_KEYS, 1, 6, true),
        ],
    };
    const OWN_KEYS: &[Key] = &[Key::Text("ab"), Key::Text("c")];
    const OWN_NAMES: [u8; names_len(OWN_KEYS)] = names(OWN_KEYS);

    const BUILT: [FieldLayout; 4] = entries(
        OWN_NAMES.len(),
        &[
            Run::Own(field(OWN_KEYS, 0, 0, false)),
            Run::Flattened(&CHILD, 8),
            Run::Own(field(OWN_KEYS, 1, 20, false)),
        ],
    );
    const NAMES: [u8; OWN_NAMES.len() + CHILD_NAMES.len()] = gathered(&[&OWN_NAMES, &CHILD_NAMES]);
    const BUILT_LAYOUT: Layout = Layout {
        names: &NAMES,
        fields: &BUILT,
    };

    #[test]
    fn a_flattened_layout_follows_its_struct_in_names_and_in_offsets() {
        let items: [&[u8]; 4] = [b"\x62ab", b"\x61x", b"\x20", b"\x61c"];
        for (at, item) in (0..).zip(items) {
            assert_eq!(BUILT_LAYOUT.name_item(at), item);
        }
        assert_eq!(
            BUILT.map(|place| (place.offset, place.omit_if_absent)),
            [(0, false), (10, false), (14, true), (20, false)]
        );
    }
}
