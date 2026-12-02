use cbor_static::{Cbor, RawCbor};

use super::identifier::{ConnectionId, IdCred, Suites};
use super::sequence::{EAD_ITEMS, Ead};

/// RFC 9528 §5.2.1's `message_1`.
///
/// ```
/// use cbor_static_conformance::edhoc::{ConnectionId, Message1, Suites};
///
/// let written = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc9529/section_2_1_message_1.cbor"));
/// let message = cbor_static::from_sequence::<Message1>(written)?;
/// assert_eq!((message.method, &message.suites_i, message.c_i), (0, &Suites::One(0), ConnectionId::Int(-14)));
/// let mut out = [0u8; 64];
/// let len = cbor_static::to_sequence(&message, &mut out)?;
/// assert_eq!(&out[..len], written);
/// assert_eq!(
///     cbor_static::from_sequence::<Message1>(b"\x03\x02\x61a\x0e").map_err(|e| (e.kind, e.offset)),
///     Err((cbor_static::ErrorKind::TypeMismatch, 4))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Message1<'a> {
    pub method: i64,
    pub suites_i: Suites,
    pub g_x: &'a [u8],
    pub c_i: ConnectionId<'a>,
    #[cbor(flatten)]
    pub ead_1: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §5.3.1's `message_2`.
///
/// ```
/// use cbor_static_conformance::edhoc::Message2;
///
/// assert_eq!(cbor_static::from_slice::<Message2>(b"\x42\x01\x02")?, Message2(b"\x01\x02"));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq, Eq)]
pub struct Message2<'a>(pub &'a [u8]);

/// RFC 9528 §5.4.1's `message_3`.
///
/// ```
/// use cbor_static_conformance::edhoc::Message3;
///
/// assert_eq!(cbor_static::from_slice::<Message3>(b"\x41\x01")?, Message3(b"\x01"));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq, Eq)]
pub struct Message3<'a>(pub &'a [u8]);

/// RFC 9528 §5.5.1's `message_4`.
///
/// ```
/// use cbor_static_conformance::edhoc::Message4;
///
/// assert_eq!(cbor_static::from_slice::<Message4>(b"\x40")?, Message4(b""));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq, Eq)]
pub struct Message4<'a>(pub &'a [u8]);

/// RFC 9528 §5.3.2's `PLAINTEXT_2`.
///
/// ```
/// use cbor_static_conformance::edhoc::{ConnectionId, IdCred, Plaintext2};
///
/// let plaintext = cbor_static::from_sequence::<Plaintext2>(b"\x27\x32\x41\x00")?;
/// assert_eq!((plaintext.c_r, plaintext.id_cred_r), (ConnectionId::Int(-8), IdCred::Int(-19)));
/// assert!(plaintext.ead_2.is_empty());
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Plaintext2<'a> {
    pub c_r: ConnectionId<'a>,
    pub id_cred_r: IdCred<'a>,
    pub signature_or_mac_2: &'a [u8],
    #[cbor(flatten)]
    pub ead_2: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §5.4.2's `PLAINTEXT_3`.
///
/// ```
/// use cbor_static::ErrorKind;
/// use cbor_static_conformance::edhoc::{IdCred, Plaintext3};
///
/// let written = b"\x2b\x41\x00";
/// let plaintext = cbor_static::from_sequence::<Plaintext3>(written)?;
/// assert_eq!((&plaintext.id_cred_i, plaintext.signature_or_mac_3), (&IdCred::Int(-12), b"\x00".as_slice()));
/// assert!(plaintext.ead_3.is_empty());
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_sequence(&plaintext, &mut out)?;
/// assert_eq!(&out[..len], written);
/// assert_eq!(
///     cbor_static::from_sequence::<Plaintext3>(b"\x2b\x41\x00\xa0").map_err(|e| (e.kind, e.offset)),
///     Err((ErrorKind::TrailingInput, 3))
/// );
/// assert_eq!(
///     cbor_static::from_sequence_partial_strict::<Plaintext3>(b"\x2b\x41\x00\x19\x00\x01").map_err(|e| (e.kind, e.offset)),
///     Err((ErrorKind::NotDeterministic, 6))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Plaintext3<'a> {
    pub id_cred_i: IdCred<'a>,
    pub signature_or_mac_3: &'a [u8],
    #[cbor(flatten)]
    pub ead_3: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §5.5.2's `PLAINTEXT_4`: `EAD_4 = (+ ead)`, the EAD items while integers follow, none
/// when nothing does. Its minimum of one is not checked, since an absent `EAD_x` and an empty one
/// are the same bytes.
///
/// ```
/// use cbor_static_conformance::edhoc::Plaintext4;
///
/// assert!(cbor_static::from_sequence::<Plaintext4>(b"")?.ead_4.is_empty());
/// let (plaintext, rest) = cbor_static::from_sequence_partial::<Plaintext4>(b"\x00\x40\x01\xa0")?;
/// assert_eq!((plaintext.ead_4.len(), rest), (2, b"\xa0".as_slice()));
/// assert_eq!(
///     cbor_static::from_sequence::<Plaintext4>(b"\x00\x01\x02\x03\x04").map_err(|e| (e.kind, e.offset)),
///     Err((cbor_static::ErrorKind::OutOfRange, 4))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Plaintext4<'a> {
    #[cbor(flatten)]
    pub ead_4: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §6's `error`: a code, and information whose type the code sets.
///
/// ```
/// use cbor_static_conformance::edhoc::ErrorMessage;
///
/// let error = cbor_static::from_sequence::<ErrorMessage>(b"\x02\x02")?;
/// assert_eq!((error.err_code, error.err_info.as_bytes()), (2, b"\x02".as_slice()));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct ErrorMessage<'a> {
    pub err_code: i64,
    pub err_info: RawCbor<'a>,
}
