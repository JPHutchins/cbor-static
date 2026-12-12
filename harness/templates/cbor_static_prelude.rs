fn roundtrip<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    exchange::<T, _>(input, out, |slot| cbor_static::Decoder::new(slot))
}

fn roundtrip_strict<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    exchange::<T, _>(input, out, |slot| cbor_static::Decoder::new_strict(slot))
}

fn exchange<'a, T, F>(input: &'a [u8], out: &mut [u8], decoder: F) -> usize
where
    T: cbor_static::Decode<'a> + cbor_static::Encode,
    F: for<'s> FnOnce(&'s mut core::mem::MaybeUninit<T>) -> cbor_static::Decoder<'a, 's, T>,
{
    let chunk = black_box(64usize).max(1);
    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    let mut decoder = decoder(&mut slot);
    let _ = input.chunks(chunk).try_for_each(|piece| match decoder.feed(piece) {
        Ok(cbor_static::Fed::NeedInput) => Ok(()),
        _ => Err(()),
    });
    let Ok(value) = decoder.finish() else { return 0 };
    let mut encoder = cbor_static::Encoder::new(&*value);
    out.chunks_mut(chunk)
        .try_fold(0, |written, piece| match encoder.resume(piece) {
            Ok(cbor_static::Progress::NeedSpace(n)) => Ok(written + n),
            Ok(cbor_static::Progress::Done(n)) => Err(written + n),
            Err(_) => Err(0),
        })
        .unwrap_or_else(|written| written)
}

fn roundtrip_slice<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    match cbor_static::from_slice::<T>(input).and_then(|value| cbor_static::to_slice(&value, out)) {
        Ok(written) => written,
        Err(error) => {
            black_box(error);
            0
        }
    }
}

fn decode_only<'a, T: cbor_static::Decode<'a>>(input: &'a [u8], _: &mut [u8]) -> usize {
    let chunk = black_box(64usize).max(1);
    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    let mut decoder = cbor_static::Decoder::new(&mut slot);
    let _ = input.chunks(chunk).try_for_each(|piece| match decoder.feed(piece) {
        Ok(cbor_static::Fed::NeedInput) => Ok(()),
        _ => Err(()),
    });
    decoder.finish().map_or(0, |value| {
        black_box(value);
        1
    })
}

fn roundtrip_indefinite<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    let mut decoder = cbor_static::Decoder::new(&mut slot);
    let _ = input.chunks(black_box(64usize).max(1)).try_for_each(|piece| match decoder.feed(piece) {
        Ok(cbor_static::Fed::NeedInput) => Ok(()),
        _ => Err(()),
    });
    decoder
        .finish()
        .ok()
        .and_then(|value| cbor_static::to_slice_indefinite(&*value, out).ok())
        .unwrap_or(0)
}

fn roundtrip_sequence<'a, T: cbor_static::SequenceDecode<'a> + cbor_static::SequenceEncode>(input: &'a [u8], out: &mut [u8]) -> usize {
    let mut slot = core::mem::MaybeUninit::<T>::uninit();
    cbor_static::decode_sequence_into(input, &mut slot)
        .ok()
        .and_then(|value| cbor_static::to_sequence(&*value, out).ok())
        .unwrap_or(0)
}

fn decode_slice<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], _: &mut [u8]) -> usize {
    match cbor_static::from_slice::<T>(input) {
        Ok(value) => {
            black_box(value);
            1
        }
        Err(error) => {
            black_box(error);
            0
        }
    }
}

fn encode_slice<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(_: &'a [u8], out: &mut [u8]) -> usize {
    match cbor_static::to_slice(unsafe { &*(black_box(0x2000_2000usize) as *const T) }, out) {
        Ok(written) => written,
        Err(error) => {
            black_box(error);
            0
        }
    }
}
