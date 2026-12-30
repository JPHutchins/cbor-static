//! # `transparent`
//!
//! A struct with exactly one field is that field on the wire:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[serde(transparent)]
//! struct Meters {
//!     value: u32,
//! }
//!
//! let mut out = [0u8; 4];
//! let len = cbor_static::to_slice(&Meters { value: 1000 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x19\x03\xe8");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! # `flatten`
//!
//! A field whose type is a derived map-form struct brings that struct's entries into its own
//! struct's map, in its place, at compile time. Its struct alone decides what an unknown
//! entry does: the flattened struct's own `deny_unknown_fields` does not apply.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(deny_unknown_fields)]
//! struct Labels {
//!     #[cbor(key = 1)]
//!     alg: i8,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Header {
//!     id: u8,
//!     #[serde(flatten)]
//!     labels: Labels,
//!     seq: u8,
//! }
//!
//! let header = Header { id: 1, labels: Labels { alg: -7 }, seq: 2 };
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&header, &mut out)?;
//! assert_eq!(&out[..len], b"\xa3\x62id\x01\x01\x26\x63seq\x02");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Header>(b"\xa4\x63seq\x02\x05\x00\x01\x26\x62id\x01", &mut slot)?,
//!     header
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The map's keys must differ, its flattened entries' included:
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Encode)]
//! struct Labels {
//!     id: u8,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! struct Header {
//!     id: u8,
//!     #[serde(flatten)]
//!     labels: Labels,
//! }
//!
//! let _ = cbor_static::to_slice(&Header { id: 1, labels: Labels { id: 2 } }, &mut [0u8; 16]);
//! ```
//!
//! And the field's type must be a struct encoded as a map:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! struct Header {
//!     #[serde(flatten)]
//!     count: u32,
//! }
//! ```
//!
//! The type has to be as visible as the struct, unless the struct is a `sequence`:
//!
//! ```compile_fail,E0446
//! #[derive(cbor_static::Cbor)]
//! struct Labels {
//!     alg: i8,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! pub struct Header {
//!     #[serde(flatten)]
//!     labels: Labels,
//! }
//! ```
//!
//! A field whose type is a derived externally tagged or `index` enum, every variant of which holds
//! a payload, or an `Option` of one, brings each variant's key into its struct's map: one of them
//! at most, as CDDL's `( 5 => bstr // 6 => bstr )` reads. A second is a duplicate key, and none is
//! `None`, or a missing field for the enum itself.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[repr(u8)]
//! #[cbor(index)]
//! enum Iv<'a> {
//!     Full(&'a [u8]) = 5,
//!     Partial(&'a [u8]) = 6,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Header<'a> {
//!     #[cbor(key = 1)]
//!     alg: i8,
//!     #[cbor(flatten)]
//!     iv: Option<Iv<'a>>,
//! }
//!
//! let header = Header { alg: -7, iv: Some(Iv::Partial(b"\x01")) };
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&header, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x01\x26\x06\x41\x01");
//! assert_eq!(cbor_static::from_slice::<Header>(&out[..len])?, header);
//! assert_eq!(
//!     cbor_static::from_slice::<Header>(b"\xa3\x01\x26\x05\x40\x06\x40").map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::DuplicateKey)
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! An enum with a unit variant has no entry to stand for it:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! enum State {
//!     Size(i64),
//!     Unknown,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! struct Slot {
//!     #[cbor(flatten)]
//!     state: State,
//! }
//! ```
//!
//! In an `array` struct, a field whose type is a derived `array` struct brings that struct's
//! elements into its own array, in its place, as COSE's `Headers` group joins each message array:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Headers<'a> {
//!     protected: &'a [u8],
//!     kid: u8,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Signed<'a> {
//!     #[serde(flatten)]
//!     headers: Headers<'a>,
//!     signature: &'a [u8],
//! }
//!
//! let signed = Signed { headers: Headers { protected: b"", kid: 7 }, signature: b"\x01" };
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&signed, &mut out)?;
//! assert_eq!(&out[..len], b"\x83\x40\x07\x41\x01");
//! assert_eq!(cbor_static::from_slice::<Signed>(&out[..len])?, signed);
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! There, the field's type must be a struct encoded as an array:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! struct Map {
//!     x: u8,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Signed {
//!     #[serde(flatten)]
//!     map: Map,
//! }
//! ```
//!
//! with no `skip`ped field, which would sit among its parent's elements:
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Child {
//!     x: u8,
//!     #[serde(skip)]
//!     cached: u8,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Parent {
//!     #[serde(flatten)]
//!     child: Child,
//!     y: u8,
//! }
//!
//! let _ = cbor_static::to_slice(&Parent { child: Child { x: 1, cached: 0 }, y: 2 }, &mut [0u8; 8]);
//! ```
//!
//! # `repr(packed)`
//!
//! A packed struct derives only when rustc knows that it is aligned for each of its fields, as one
//! of bytes is. One packed to a single byte is refused when it holds a `u32`:
//!
//! ```compile_fail,E0793
//! #[derive(cbor_static::Cbor)]
//! #[repr(C, packed)]
//! struct Frame {
//!     kind: u8,
//!     len: u32,
//! }
//! ```
//!
//! So is any packed struct with a field of a generic type `T`, or of `[u8; N]` with a generic `N`,
//! whose alignment rustc doesn't know:
//!
//! ```compile_fail,E0793
//! #[derive(cbor_static::Cbor)]
//! #[repr(C, packed)]
//! struct Frame<const N: usize> {
//!     kind: u8,
//!     data: [u8; N],
//! }
//! ```
//!
//! # `skip_serializing_if = "Option::is_none"` in an `array` struct
//!
//! An `array` struct's `Option` fields are null when absent, and absent ones at its end are left
//! out. Those that take `skip_serializing_if` are left out wherever they are, so that an optional
//! element may come before required ones, as in COSE's `Sig_structure`. On decode, the element
//! count says how many of them are present: the first ones in declaration order.
//!
//! ```
//! use cbor_static::ErrorKind;
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Signed {
//!     context: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     signer: Option<u8>,
//!     payload: u8,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Signed { context: 1, signer: None, payload: 3 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\x03");
//! assert_eq!(
//!     cbor_static::from_slice::<Signed>(b"\x83\x01\x02\x03")?,
//!     Signed { context: 1, signer: Some(2), payload: 3 }
//! );
//! assert_eq!(
//!     cbor_static::from_slice::<Signed>(b"\x9f\x01\x03\xff").map_err(|e| e.kind),
//!     Err(ErrorKind::Unsupported)
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A flattened struct's such fields count in its parent's array, so a parent that flattens one is
//! counted too, and it cannot also flatten a struct whose absent `Option`s are null instead:
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Counted {
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     a: Option<u8>,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Nulled {
//!     b: Option<u8>,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Both {
//!     #[serde(flatten)]
//!     counted: Counted,
//!     #[serde(flatten)]
//!     nulled: Nulled,
//! }
//!
//! let _ = cbor_static::to_slice(&Both { counted: Counted { a: None }, nulled: Nulled { b: None } }, &mut [0u8; 8]);
//! ```
//!
//! An indefinite-length array's count is unknown at its head, so it is refused. The count cannot
//! say which of two such fields is the present one, so, of `[a, ? b, c, ? d]`, a value with `d`
//! but not `b` would be read back as another value, and encoding it is refused instead:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[cbor(array)]
//! struct Twice {
//!     a: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     b: Option<u8>,
//!     c: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     d: Option<u8>,
//! }
//!
//! assert_eq!(
//!     cbor_static::to_slice(&Twice { a: 1, b: None, c: 3, d: Some(4) }, &mut [0u8; 8])
//!         .map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::OutOfRange)
//! );
//! ```
//!
//! # `sequence`
//!
//! A struct whose fields are consecutive top-level items, with no array around them: an RFC 8742
//! CBOR sequence, as EDHOC sends its messages. It is the `array` form without the head, so its
//! trailing absent `Option`s are left out and its `flatten` fields splice `array` structs. On
//! decode it leaves the items after its own to the caller. It is coded only whole, by
//! [`crate::to_sequence`], [`crate::from_sequence`] and their siblings, or as the contents of a
//! [`crate::Wrapped`]:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(sequence)]
//! struct Info<'a> {
//!     label: i8,
//!     context: &'a [u8],
//!     length: u8,
//! }
//!
//! let info = Info { label: 10, context: b"", length: 32 };
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_sequence(&info, &mut out)?;
//! assert_eq!(&out[..len], b"\x0a\x40\x18\x20");
//! assert_eq!(cbor_static::from_sequence::<Info>(&out[..len])?, info);
//!
//! let len = cbor_static::to_slice(&cbor_static::Wrapped(info), &mut out)?;
//! assert_eq!(&out[..len], b"\x44\x0a\x40\x18\x20");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! With no head to count its items, a sequence's `skip_serializing_if` field is present when the
//! next item's head starts its value, and its value cannot start an item a field it may stand
//! before also starts:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(sequence)]
//! struct Ead<'a> {
//!     label: i8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     value: Option<&'a [u8]>,
//!     next: i8,
//! }
//!
//! assert_eq!(cbor_static::from_sequence::<Ead>(b"\x01\x41\x00\x02")?.value, Some(b"\x00".as_slice()));
//! assert_eq!(cbor_static::from_sequence::<Ead>(b"\x01\x02")?.value, None);
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Decode)]
//! #[cbor(sequence)]
//! struct Overlapping {
//!     first: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     middle: Option<u8>,
//!     last: u8,
//! }
//!
//! let _ = cbor_static::from_sequence::<Overlapping>(b"\x01\x02");
//! ```
//!
//! It may in a sequence that is only encoded, which derives [`crate::Encode`] alone:
//!
//! ```
//! #[derive(cbor_static::Encode)]
//! #[cbor(sequence)]
//! struct Overlapping {
//!     first: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     middle: Option<u8>,
//!     last: u8,
//! }
//!
//! let mut out = [0u8; 4];
//! let len = cbor_static::to_sequence(&Overlapping { first: 1, middle: None, last: 3 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x01\x03");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A sequence whose every field is such may be empty. Any other always writes a field, or its
//! encoding could be no bytes at all, which no decoder reads:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(sequence)]
//! struct Notes<'a> {
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     note: Option<&'a str>,
//! }
//!
//! assert_eq!(cbor_static::from_sequence::<Notes>(b"")?, Notes { note: None });
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Encode)]
//! #[cbor(sequence)]
//! struct Absent {
//!     a: Option<u8>,
//! }
//!
//! let _ = cbor_static::to_sequence(&Absent { a: None }, &mut [0u8; 4]);
//! ```
//!
//! With `alloc` or `heapless`, a last `flatten` field may be a `Vec` of `array` structs, each of
//! whose fields are items of the sequence. It takes elements for as long as the next item starts
//! one:
//!
//! ```
//! # #[cfg(feature = "alloc")]
//! # {
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Reading {
//!     id: u8,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(sequence)]
//! struct Message {
//!     method: u8,
//!     #[cbor(flatten)]
//!     readings: Vec<Reading>,
//! }
//!
//! let message = Message { method: 1, readings: vec![Reading { id: 5 }, Reading { id: 6 }] };
//! let mut out = [0u8; 4];
//! let len = cbor_static::to_sequence(&message, &mut out)?;
//! assert_eq!(&out[..len], b"\x01\x05\x06");
//! assert_eq!(
//!     cbor_static::from_sequence_partial(b"\x01\x05\x06\x60")?,
//!     (message, b"\x60".as_slice())
//! );
//! # }
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The derive knows a `Vec` by its name, so the field's type can't be an alias of one:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! #[cbor(array)]
//! struct Reading {
//!     id: u8,
//! }
//!
//! type Readings = Vec<Reading>;
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(sequence)]
//! struct Message {
//!     method: u8,
//!     #[cbor(flatten)]
//!     readings: Readings,
//! }
//! ```
//!
//! A sequence is no item, so it implements neither `Encode` nor `Decode`, and it nests in no other
//! type: not in an `Option`,
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! #[cbor(sequence)]
//! struct Group {
//!     a: u8,
//! }
//!
//! let _ = cbor_static::to_slice(&Some(Group { a: 1 }), &mut [0u8; 4]);
//! ```
//!
//! nor an array,
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Decode)]
//! #[cbor(sequence)]
//! struct Group {
//!     a: u8,
//! }
//!
//! let _ = cbor_static::from_slice::<[Group; 2]>(b"\x82\x01\x02");
//! ```
//!
//! nor a struct's field (with `alloc`, [`crate::SequenceEncode`] shows a `Vec` too):
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! #[cbor(sequence)]
//! struct Group {
//!     a: u8,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! struct Holder {
//!     group: Group,
//! }
//! ```
