//! Every CBOR item of both traces, one case each: it decodes as the type its caption names and
//! re-encodes byte for byte.

use cbor_static::{Cbor, Decode, Encode, Error, SequenceDecode, SequenceEncode};
use cbor_static_conformance::edhoc::{Ead, Profile};

/// An RFC 9529 caption, camel-cased by `nix/rfc-vectors.nix`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    A3,
    A4,
    CI,
    CR,
    Context2,
    Context3,
    ContextForKeyUpdate,
    CredI,
    CredR,
    Ead1,
    Ead2,
    Ead3,
    Ead4,
    Error,
    GX,
    GY,
    HMessage1,
    IdCredI,
    IdCredR,
    InfoForIv3,
    InfoForIv4,
    InfoForK3,
    InfoForK4,
    InfoForKeyUpdate,
    InfoForKeystream2,
    InfoForMac2,
    InfoForMac3,
    InfoForOscoreMasterSalt,
    InfoForOscoreMasterSecret,
    InfoForPrkExporter,
    InfoForPrkOut,
    InfoForSalt3e2m,
    InfoForSalt4e3m,
    InputToCalculateTh2,
    InputToCalculateTh3,
    InputToCalculateTh4,
    Mac2,
    Mac3,
    Message1,
    Message2,
    Message3,
    Message4,
    MessageToBeSignedInMessage2,
    MessageToBeSignedInMessage3,
    Method,
    Plaintext2,
    Plaintext3,
    Plaintext4,
    SignatureOrMac2,
    SignatureOrMac3,
    SuitesI,
    Th2,
    Th3,
    Th4,
}

/// `EAD_x` on its own: a sequence of only EAD items.
#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
pub struct EadItems<'a> {
    #[cbor(flatten)]
    pub eads: heapless::Vec<Ead<'a>, 4>,
}

/// A transcript input decoded from the whole of `input` under `profile`, and written back.
pub fn transcribed<'a, Plaintext: SequenceDecode<'a> + SequenceEncode>(
    input: &'a [u8],
    profile: Profile,
) -> Result<Vec<u8>, Error> {
    use cbor_static_conformance::edhoc::TranscriptInput;

    let mut out = vec![0u8; 4096];
    TranscriptInput::<Plaintext>::from_sequence_under(input, profile)
        .and_then(|transcript| transcript.to_sequence(&mut out))
        .map(|len| out[..len].to_vec())
}

/// A `#[cbor(sequence)]` group, decoded under `profile` and re-encoded.
pub fn sequenced<'a, Group: SequenceDecode<'a> + SequenceEncode>(
    input: &'a [u8],
    profile: Profile,
) -> Result<Vec<u8>, Error> {
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::uninit();
    let mut out = vec![0u8; 4096];
    match profile {
        Profile::Default => cbor_static::decode_sequence_into::<Group>(input, &mut slot),
        Profile::Strict => cbor_static::decode_sequence_strict_into::<Group>(input, &mut slot),
    }
    .and_then(|group| cbor_static::to_sequence(group, &mut out))
    .map(|len| out[..len].to_vec())
}

/// What an item is: the type it decodes as, and the EAD group's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Method,
    Suites,
    Bytes,
    ConnectionId,
    IdCred,
    Cred,
    Eads(u8),
    Message1,
    Message2,
    Message3,
    Message4,
    Plaintext2,
    Plaintext3,
    Plaintext4,
    Error,
    Context2,
    Context3,
    Th2Input,
    Th3Input,
    Th4Input,
    Info,
    SigStructure,
    EncStructure,
}

pub const fn kind(item: Item) -> Kind {
    match item {
        Item::Method => Kind::Method,
        Item::SuitesI => Kind::Suites,
        Item::GX
        | Item::GY
        | Item::HMessage1
        | Item::Th2
        | Item::Th3
        | Item::Th4
        | Item::Mac2
        | Item::Mac3
        | Item::SignatureOrMac2
        | Item::SignatureOrMac3
        | Item::ContextForKeyUpdate => Kind::Bytes,
        Item::CI | Item::CR => Kind::ConnectionId,
        Item::IdCredI | Item::IdCredR => Kind::IdCred,
        Item::CredI | Item::CredR => Kind::Cred,
        Item::Ead1 => Kind::Eads(1),
        Item::Ead2 => Kind::Eads(2),
        Item::Ead3 => Kind::Eads(3),
        Item::Ead4 => Kind::Eads(4),
        Item::Message1 => Kind::Message1,
        Item::Message2 => Kind::Message2,
        Item::Message3 => Kind::Message3,
        Item::Message4 => Kind::Message4,
        Item::Plaintext2 => Kind::Plaintext2,
        Item::Plaintext3 => Kind::Plaintext3,
        Item::Plaintext4 => Kind::Plaintext4,
        Item::Error => Kind::Error,
        Item::Context2 => Kind::Context2,
        Item::Context3 => Kind::Context3,
        Item::InputToCalculateTh2 => Kind::Th2Input,
        Item::InputToCalculateTh3 => Kind::Th3Input,
        Item::InputToCalculateTh4 => Kind::Th4Input,
        Item::InfoForIv3
        | Item::InfoForIv4
        | Item::InfoForK3
        | Item::InfoForK4
        | Item::InfoForKeyUpdate
        | Item::InfoForKeystream2
        | Item::InfoForMac2
        | Item::InfoForMac3
        | Item::InfoForOscoreMasterSalt
        | Item::InfoForOscoreMasterSecret
        | Item::InfoForPrkExporter
        | Item::InfoForPrkOut
        | Item::InfoForSalt3e2m
        | Item::InfoForSalt4e3m => Kind::Info,
        Item::MessageToBeSignedInMessage2 | Item::MessageToBeSignedInMessage3 => Kind::SigStructure,
        Item::A3 | Item::A4 => Kind::EncStructure,
    }
}

/// One item decoded under `profile`, and written back.
fn reencode_under<'a, T: Decode<'a> + Encode>(
    input: &'a [u8],
    profile: Profile,
) -> Result<Vec<u8>, Error> {
    use crate::common::{encode, reencode};

    match profile {
        Profile::Default => reencode::<T>(input),
        Profile::Strict => encode(cbor_static::decode_strict_into::<T>(
            input,
            &mut core::mem::MaybeUninit::uninit(),
        )?),
    }
}

/// The item, decoded as its kind's type and re-encoded.
pub fn reencoded(item: Item, input: &[u8]) -> Result<Vec<u8>, Error> {
    reencoded_under(item, input, Profile::Default)
}

/// The item, decoded as its kind's type under `profile` and re-encoded.
pub fn reencoded_under(item: Item, input: &[u8], profile: Profile) -> Result<Vec<u8>, Error> {
    use cbor_static_conformance::cose::{EncStructure, SigStructure};
    use cbor_static_conformance::edhoc::{
        ConnectionId, Context2, Context3, Cred, ErrorMessage, IdCred, Info, Message1, Message2,
        Message3, Message4, Plaintext2, Plaintext3, Plaintext4, Suites, Th2Input,
    };

    match kind(item) {
        Kind::Method => reencode_under::<i64>(input, profile),
        Kind::Suites => reencode_under::<Suites>(input, profile),
        Kind::Bytes => reencode_under::<&[u8]>(input, profile),
        Kind::ConnectionId => reencode_under::<ConnectionId>(input, profile),
        Kind::IdCred => reencode_under::<IdCred>(input, profile),
        Kind::Cred => reencode_under::<Cred>(input, profile),
        Kind::Eads(_) => sequenced::<EadItems>(input, profile),
        Kind::Message1 => sequenced::<Message1>(input, profile),
        Kind::Message2 => reencode_under::<Message2>(input, profile),
        Kind::Message3 => reencode_under::<Message3>(input, profile),
        Kind::Message4 => reencode_under::<Message4>(input, profile),
        Kind::Plaintext2 => sequenced::<Plaintext2>(input, profile),
        Kind::Plaintext3 => sequenced::<Plaintext3>(input, profile),
        Kind::Plaintext4 => sequenced::<Plaintext4>(input, profile),
        Kind::Error => sequenced::<ErrorMessage>(input, profile),
        Kind::Context2 => sequenced::<Context2>(input, profile),
        Kind::Context3 => sequenced::<Context3>(input, profile),
        Kind::Th2Input => sequenced::<Th2Input>(input, profile),
        Kind::Th3Input => transcribed::<Plaintext2>(input, profile),
        Kind::Th4Input => transcribed::<Plaintext3>(input, profile),
        Kind::Info => sequenced::<Info>(input, profile),
        Kind::SigStructure => reencode_under::<SigStructure>(input, profile),
        Kind::EncStructure => reencode_under::<EncStructure>(input, profile),
    }
}

macro_rules! rfc9529_cases {
    ($(($test:ident, $section:literal, $item:ident)),* $(,)?) => {
        $(
            #[test]
            fn $test() {
                assert_eq!(
                    reencoded(Item::$item, rfc9529!($test)).as_deref(),
                    Ok(rfc9529!($test))
                );
            }
        )*
    };
}

include!(concat!(env!("RFC_VECTORS"), "/rfc9529_cases.rs"));
