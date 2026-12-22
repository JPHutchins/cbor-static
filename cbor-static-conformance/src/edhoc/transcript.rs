use cbor_static::{Cbor, Error, SequenceDecode, SequenceEncode};

use super::identifier::{ConnectionId, Cred, IdCred};
use super::sequence::{EAD_ITEMS, Ead, Profile, sequence};

/// RFC 9528 §4.1.2's `info`, the input of `EDHOC_Expand`.
///
/// ```
/// use cbor_static_conformance::edhoc::Info;
///
/// let written = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc9529/section_3_9_info_for_keyupdate.cbor"));
/// let info = cbor_static::from_sequence::<Info>(written)?;
/// assert_eq!((info.label, info.context.len(), info.length), (11, 16, 32));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq, Eq)]
#[cbor(sequence)]
pub struct Info<'a> {
    pub label: i64,
    pub context: &'a [u8],
    pub length: u64,
}

/// RFC 9528 §5.3.2's `context_2`, which `MAC_2` is computed over.
///
/// ```
/// use cbor_static_conformance::edhoc::{Context2, Cred};
///
/// let written = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc9529/section_3_4_context_2.cbor"));
/// let context = cbor_static::from_sequence::<Context2>(written)?;
/// assert!(matches!(context.cred_r, Cred::Ccs(_)));
/// let mut out = [0u8; 256];
/// let len = cbor_static::to_sequence(&context, &mut out)?;
/// assert_eq!(&out[..len], written);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Context2<'a> {
    pub c_r: ConnectionId<'a>,
    pub id_cred_r: IdCred<'a>,
    pub th_2: &'a [u8],
    pub cred_r: Cred<'a>,
    #[cbor(flatten)]
    pub ead_2: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §5.4.2's `context_3`, which `MAC_3` is computed over.
///
/// ```
/// use cbor_static_conformance::edhoc::Context3;
///
/// let written = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc9529/section_3_5_context_3.cbor"));
/// let mut out = [0u8; 256];
/// let len = cbor_static::to_sequence(&cbor_static::from_sequence::<Context3>(written)?, &mut out)?;
/// assert_eq!(&out[..len], written);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct Context3<'a> {
    pub id_cred_i: IdCred<'a>,
    pub th_3: &'a [u8],
    pub cred_i: Cred<'a>,
    #[cbor(flatten)]
    pub ead_3: heapless::Vec<Ead<'a>, EAD_ITEMS>,
}

/// RFC 9528 §5.3.2's input to `TH_2`: `G_Y` and `H(message_1)`.
///
/// ```
/// use cbor_static_conformance::edhoc::Th2Input;
///
/// let input = cbor_static::from_sequence::<Th2Input>(b"\x41\x01\x41\x02")?;
/// assert_eq!((input.g_y, input.hash_message_1), (b"\x01".as_slice(), b"\x02".as_slice()));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq, Eq)]
#[cbor(sequence)]
pub struct Th2Input<'a> {
    pub g_y: &'a [u8],
    pub hash_message_1: &'a [u8],
}

/// RFC 9528 §5.3.2's `<< TH_2, CRED_R, ? EAD_2 >>`, the external AAD message 2 signs, and §5.4.2's
/// for message 3, without the EAD items, which keep their hand-written form.
///
/// ```
/// use cbor_static::Wrapped;
/// use cbor_static_conformance::edhoc::{Cred, ExternalAad};
///
/// let aad: Wrapped<ExternalAad> = cbor_static::from_slice(b"\x44\x41\x01\x41\x30")?;
/// assert_eq!((aad.0.th, aad.0.cred), (b"\x01".as_slice(), Cred::Certificate(b"\x30")));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct ExternalAad<'a> {
    pub th: &'a [u8],
    #[serde(borrow)]
    pub cred: Cred<'a>,
}

/// RFC 9528 §5.3.2 and §5.4.2's input to `TH_3` and `TH_4`: the previous transcript hash, the
/// previous plaintext's items, and the sender's credential. A plaintext's last EAD item may lack
/// its value, and a credential may be a byte string, so the credential is read as the last item
/// and the plaintext as everything before it; the group runs to the end of its input.
///
/// ```
/// use cbor_static_conformance::edhoc::{Cred, Ead, Plaintext3, TranscriptInput};
///
/// let written = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc9529/section_3_5_input_to_calculate_th_4.cbor"));
/// let input = TranscriptInput::<Plaintext3>::from_sequence(written)?;
/// assert_eq!(input.th.len(), 32);
///
/// let valueless_ead_then_certificate = b"\x41\x00\x32\x41\x00\x01\x41\x30";
/// let input = TranscriptInput::<Plaintext3>::from_sequence(valueless_ead_then_certificate)?;
/// assert_eq!(
///     (input.plaintext.ead_3.as_slice(), input.cred),
///     ([Ead { label: 1, value: None }].as_slice(), Cred::Certificate(b"\x30"))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Debug, PartialEq)]
pub struct TranscriptInput<'a, Plaintext> {
    pub th: &'a [u8],
    pub plaintext: Plaintext,
    pub cred: Cred<'a>,
}

impl<'a, Plaintext: SequenceDecode<'a> + SequenceEncode> TranscriptInput<'a, Plaintext> {
    /// The input that is the whole of `input`.
    ///
    /// # Errors
    ///
    /// When an item is malformed or of the wrong type, input ends inside it, or items follow it.
    pub fn from_sequence(input: &'a [u8]) -> Result<Self, Error> {
        Self::from_sequence_under(input, Profile::Default)
    }

    /// [`TranscriptInput::from_sequence`] under the Strict profile, which RFC 9528 §9.8 lets a
    /// receiver apply.
    ///
    /// # Errors
    ///
    /// As [`TranscriptInput::from_sequence`], and when an item is not deterministically encoded.
    pub fn from_sequence_strict(input: &'a [u8]) -> Result<Self, Error> {
        Self::from_sequence_under(input, Profile::Strict)
    }

    /// The input that is the whole of `input`, each item read under `profile`.
    ///
    /// # Errors
    ///
    /// As [`TranscriptInput::from_sequence`].
    pub fn from_sequence_under(input: &'a [u8], profile: Profile) -> Result<Self, Error> {
        use super::sequence::{item, last_item, placed};
        use cbor_static::ErrorKind;

        let (th, rest) = item(profile, input, input)?;
        let (plaintext_items, cred_item) = rest.split_at(rest.len() - last_item(rest).len());
        let plaintext = sequence(profile, plaintext_items).map_err(|e| placed(e, input, rest))?;
        let (cred, after) = item(profile, input, cred_item)?;
        if after.is_empty() {
            Ok(Self {
                th,
                plaintext,
                cred,
            })
        } else {
            Err(placed(Error::from(ErrorKind::TrailingInput), input, after))
        }
    }

    /// Writes the input into `out`, and returns its length.
    ///
    /// # Errors
    ///
    /// When `out` is too small.
    pub fn to_sequence(&self, out: &mut [u8]) -> Result<usize, Error> {
        use super::sequence::{put, put_sequence};

        put(&self.th, out, 0)
            .and_then(|at| put_sequence(&self.plaintext, out, at))
            .and_then(|at| put(&self.cred, out, at))
    }
}
