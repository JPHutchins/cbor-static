#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;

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

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(cbor_static::Cbor)]
pub struct Msg0<'a> {
    #[serde(rename = "value")] pub f_value: bool,
    #[serde(rename = "buf")] pub f_buf: bool,
    #[serde(rename = "confirmed")] pub f_confirmed: &'a [u8],
    #[serde(rename = "len")] pub f_len: &'a [u8],
    #[serde(rename = "rsn")] pub f_rsn: i32,
    #[serde(rename = "name")] pub f_name: bool,
}


fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg0>(input, out) }

#[derive(cbor_static::Cbor)]
pub struct Msg1 {
    #[serde(rename = "count")] pub f_count: u32,
    #[serde(rename = "err")] pub f_err: i32,
    #[serde(rename = "status")] pub f_status: u32,
    #[serde(rename = "value")] pub f_value: bool,
}


fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg1>(input, out) }

#[derive(cbor_static::Cbor)]
pub struct Msg2<'a> {
    #[serde(rename = "data")] pub f_data: u64,
    #[serde(rename = "bootable")] pub f_bootable: &'a str,
    #[serde(rename = "msg")] pub f_msg: &'a [u8],
}


fn roundtrip_msg2(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg2>(input, out) }

#[derive(cbor_static::Cbor)]
pub struct Msg3<'a> {
    #[serde(rename = "count", default, skip_serializing_if = "Option::is_none")] pub f_count: Option<u32>,
    #[serde(rename = "mtu")] pub f_mtu: bool,
    #[serde(rename = "upgrade")] pub f_upgrade: &'a str,
    #[serde(rename = "bootable", default, skip_serializing_if = "Option::is_none")] pub f_bootable: Option<u32>,
}


fn roundtrip_msg3(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg3>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    black_box(roundtrip_msg2(input, out));
    black_box(roundtrip_msg3(input, out));
    loop {}
}
