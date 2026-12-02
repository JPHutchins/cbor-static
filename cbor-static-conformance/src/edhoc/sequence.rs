use cbor_static::{Cbor, Decode, Encode, Error, ErrorKind, SequenceDecode, SequenceEncode};

/// The decoding profile a sequence's items are each read under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Default,
    Strict,
}

/// The most EAD items one message carries.
pub(crate) const EAD_ITEMS: usize = 4;

/// RFC 9528 §3.8's `ead`: a label, and a value when a byte string follows it. Its items follow one
/// another inside a message, so it is an `array` group each message flattens.
///
/// ```
/// use cbor_static_conformance::edhoc::{Ead, Plaintext4};
///
/// let plaintext = cbor_static::from_sequence::<Plaintext4>(b"\x00\x41\xe9\x20")?;
/// assert_eq!(
///     plaintext.ead_4.as_slice(),
///     [Ead { label: 0, value: Some(b"\xe9") }, Ead { label: -1, value: None }]
/// );
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_sequence(&plaintext, &mut out)?;
/// assert_eq!(&out[..len], b"\x00\x41\xe9\x20");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq, Eq)]
#[cbor(array)]
pub struct Ead<'a> {
    pub label: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<&'a [u8]>,
}

/// The sequence that is the whole of `input`, each item read under `profile`.
pub(crate) fn sequence<'a, T: SequenceDecode<'a>>(
    profile: Profile,
    input: &'a [u8],
) -> Result<T, Error> {
    match profile {
        Profile::Default => cbor_static::from_sequence(input),
        Profile::Strict => {
            cbor_static::from_sequence_partial_strict(input).and_then(|(value, rest)| {
                if rest.is_empty() {
                    Ok(value)
                } else {
                    Err(placed(Error::from(ErrorKind::TrailingInput), input, rest))
                }
            })
        }
    }
}

/// One item at `rest`, which `whole` ends with, read under `profile`.
pub(crate) fn item<'a, T: Decode<'a>>(
    profile: Profile,
    whole: &'a [u8],
    rest: &'a [u8],
) -> Result<(T, &'a [u8]), Error> {
    match profile {
        Profile::Default => cbor_static::from_slice_partial(rest),
        Profile::Strict => cbor_static::from_slice_partial_strict(rest),
    }
    .map_err(|error| placed(error, whole, rest))
}

/// Writes the sequence `value` into `out` from `at`, and returns where it ends.
pub(crate) fn put_sequence<T: SequenceEncode>(
    value: &T,
    out: &mut [u8],
    at: usize,
) -> Result<usize, Error> {
    out.get_mut(at..)
        .ok_or_else(|| Error::from(ErrorKind::BufferTooSmall))
        .and_then(|rest| cbor_static::to_sequence(value, rest))
        .map(|len| at + len)
}

/// Writes one item into `out` from `at`, and returns where it ends.
pub(crate) fn put<T: Encode>(value: &T, out: &mut [u8], at: usize) -> Result<usize, Error> {
    out.get_mut(at..)
        .ok_or_else(|| Error::from(ErrorKind::BufferTooSmall))
        .and_then(|rest| cbor_static::to_slice(value, rest))
        .map(|len| at + len)
}

/// The last item of `input`, as written; all of it when it holds one or none.
pub(crate) fn last_item(input: &[u8]) -> &[u8] {
    core::iter::successors(Some(input), |rest| {
        cbor_static::from_slice_partial::<cbor_static::RawCbor>(rest)
            .ok()
            .map(|(_, after)| after)
            .filter(|after| !after.is_empty())
    })
    .last()
    .unwrap_or(input)
}

/// The error of an item at `rest`, placed in `whole`.
pub(crate) fn placed(mut error: Error, whole: &[u8], rest: &[u8]) -> Error {
    error.offset = error
        .offset
        .saturating_add(u32::try_from(whole.len() - rest.len()).unwrap_or(u32::MAX));
    error
}
