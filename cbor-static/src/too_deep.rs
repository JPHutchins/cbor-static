#![deny(unsafe_code)]

use crate::engine::{Item, absent_option, dec_option, enc_option, none};
use crate::error::ErrorKind;
use crate::lead::Lead;
use crate::scalar::{Heads, Scalar, scalar};
use crate::schema::{DecKind, Decode, EncKind, Encode, Payload};
use crate::sizes::MaxEncodedLen;

/// Ends a recursive type, which takes a type parameter at its recursive field, in a
/// container such as an `Option`, a `Vec` or an [`crate::ArrayRef`], nested to the depth it allows.
/// It has no values, so nothing ever encodes one, and any item decoded into it is
/// [`ErrorKind::LimitExceeded`].
///
/// A value within the depth decodes and round-trips:
///
/// ```
/// use cbor_static::TooDeep;
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Node<Inner> {
///     value: u32,
///     next: Option<Inner>,
/// }
///
/// let two = b"\xa2\x65value\x01\x64next\xa2\x65value\x02\x64next\xf6";
/// let node: Node<Node<TooDeep>> = cbor_static::from_slice(two)?;
/// assert_eq!(node, Node { value: 1, next: Some(Node { value: 2, next: None }) });
///
/// let mut out = [0u8; 32];
/// let len = cbor_static::to_slice(&node, &mut out)?;
/// assert_eq!(&out[..len], two);
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// One level deeper is refused where the `TooDeep` sits: [`crate::Error::field`] is its place in
/// the struct or owned container holding it, here the struct's field `next` (0 under the feature
/// `lean-errors`):
///
/// ```
/// use cbor_static::{ErrorKind, TooDeep};
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Node<Inner> {
///     value: u32,
///     next: Option<Inner>,
/// }
///
/// assert_eq!(
///     cbor_static::from_slice::<Node<Node<TooDeep>>>(
///         b"\xa2\x65value\x01\x64next\xa2\x65value\x02\x64next\xa1\x65value\x03"
///     )
///     .map_err(|e| (e.kind, e.field)),
///     Err((ErrorKind::LimitExceeded, if cfg!(feature = "lean-errors") { 0 } else { 1 }))
/// );
/// ```
///
/// In a raw view, whose elements a decoder of its own checks, the place is the outermost view's,
/// here the forest's field `trees` and not a tree's `children`, its field 0:
///
/// ```
/// use cbor_static::{ArrayRef, ErrorKind, TooDeep};
///
/// #[derive(cbor_static::Cbor)]
/// #[cbor(array)]
/// struct Tree<'a, Inner> {
///     children: ArrayRef<'a, Inner>,
///     value: u32,
/// }
///
/// #[derive(cbor_static::Cbor)]
/// #[cbor(array)]
/// struct Forest<'a> {
///     name: &'a str,
///     trees: ArrayRef<'a, Tree<'a, Tree<'a, TooDeep>>>,
/// }
///
/// assert!(
///     cbor_static::from_slice::<Forest>(b"\x82\x61a\x81\x82\x81\x82\x80\x02\x01")?
///         .trees
///         .iter()
///         .flat_map(|tree| tree.children.iter())
///         .map(|child| child.value)
///         .eq([2])
/// );
/// assert_eq!(
///     cbor_static::from_slice::<Forest>(b"\x82\x61a\x81\x82\x81\x82\x81\x82\x80\x03\x02\x01")
///         .map(|_| ())
///         .map_err(|e| (e.kind, e.field)),
///     Err((ErrorKind::LimitExceeded, if cfg!(feature = "lean-errors") { 0 } else { 1 }))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// A view also refuses, as [`ErrorKind::LimitExceeded`], an item that nests indefinite-length ones
/// past the limits of [`crate::Tokens`], however deep its type goes.
///
/// A type that holds itself does not compile:
///
/// ```compile_fail
/// #[derive(cbor_static::Cbor)]
/// struct Node<'a> {
///     value: u32,
///     children: cbor_static::ArrayRef<'a, Node<'a>>,
/// }
/// ```
#[cfg_attr(
    feature = "heapless",
    doc = r#"
In a `Vec`, the place is the element's index, so the first element too deep is element 0:

```
use cbor_static::{ErrorKind, TooDeep};
use heapless::Vec;

#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[cbor(array)]
struct Tree<Inner> {
    value: u32,
    children: Vec<Inner, 2>,
}

type Two = Tree<Tree<TooDeep>>;

assert_eq!(
    cbor_static::from_slice::<Two>(b"\x82\x01\x82\x82\x02\x80\x82\x03\x80")?
        .children
        .iter()
        .map(|child| child.value)
        .sum::<u32>(),
    5
);
assert_eq!(
    cbor_static::from_slice::<Two>(b"\x82\x01\x81\x82\x02\x81\x82\x03\x80")
        .map_err(|e| (e.kind, e.field)),
    Err((ErrorKind::LimitExceeded, 0))
);
# Ok::<(), cbor_static::Error>(())
```
"#
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TooDeep {}

impl Scalar for TooDeep {
    const LEAD: Lead = Lead::ANY;

    fn encode<H: Heads>(self, _: &mut H) -> H::Written {
        match self {}
    }

    fn decode(_: &Item<'_>) -> Result<Self, ErrorKind> {
        Err(ErrorKind::LimitExceeded)
    }
}

scalar!(TooDeep);

/// ```
/// assert_eq!(<cbor_static::TooDeep as cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN, 0);
/// ```
impl MaxEncodedLen for TooDeep {
    const MAX_ENCODED_LEN: usize = 0;
}
