#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;

fn roundtrip<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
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
#[cbor(array)]
pub struct Msg0<'a> {
    pub f_value: bool,
    pub f_buf: bool,
    pub f_confirmed: &'a [u8],
    pub f_len: &'a [u8],
    pub f_rsn: i32,
    pub f_name: bool,
}


fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg0>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg1 {
    pub f_count: u32,
    pub f_err: i32,
    pub f_status: u32,
    pub f_value: bool,
}


fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg1>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg2<'a> {
    pub f_data: u64,
    pub f_bootable: &'a str,
    pub f_msg: &'a [u8],
}


fn roundtrip_msg2(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg2>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg3<'a> {
    pub f_count: Option<u32>,
    pub f_mtu: bool,
    pub f_upgrade: &'a str,
    pub f_bootable: Option<u32>,
}


fn roundtrip_msg3(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg3>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg4 {
    pub f_version: bool,
    pub f_sha: u64,
    pub f_ts: u32,
    pub f_pending: u32,
}


fn roundtrip_msg4(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg4>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg5<'a> {
    pub f_ts: &'a str,
    pub f_bootable: &'a str,
    pub f_status: Option<u32>,
    pub f_flags: u32,
    pub f_msg: &'a [u8],
}


fn roundtrip_msg5(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg5>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg6 {
    pub f_permanent: u32,
    pub f_value: u32,
    pub f_rsn: u64,
}


fn roundtrip_msg6(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg6>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg7<'a> {
    pub f_upgrade: &'a [u8],
    pub f_pending: Option<u32>,
    pub f_group: u32,
    pub f_len: i32,
    pub f_data: Option<u32>,
}


fn roundtrip_msg7(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg7>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg8<'a> {
    pub f_bootable: &'a str,
    pub f_pending: u32,
    pub f_upgrade: u32,
    pub f_slot: u64,
}


fn roundtrip_msg8(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg8>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg9 {
    pub f_seq: u32,
    pub f_bootable: i32,
    pub f_rsn: Option<u32>,
    pub f_upgrade: bool,
    pub f_image: Option<u32>,
    pub f_id: u32,
}


fn roundtrip_msg9(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg9>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg10 {
    pub f_confirmed: u32,
    pub f_permanent: u64,
    pub f_count: bool,
}


fn roundtrip_msg10(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg10>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg11<'a> {
    pub f_err: Option<u32>,
    pub f_mtu: &'a [u8],
    pub f_size: Option<u32>,
    pub f_value: u64,
    pub f_active: u64,
    pub f_status: &'a [u8],
}


fn roundtrip_msg11(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg11>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg12<'a> {
    pub f_rsn: bool,
    pub f_id: u32,
    pub f_name: i32,
    pub f_buf: bool,
    pub f_bootable: i32,
    pub f_upgrade: &'a str,
}


fn roundtrip_msg12(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg12>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg13<'a> {
    pub f_version: u64,
    pub f_id: &'a str,
    pub f_size: u64,
    pub f_status: &'a str,
    pub f_err: u64,
}


fn roundtrip_msg13(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg13>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg14<'a> {
    pub f_seq: &'a str,
    pub f_flags: Option<u32>,
    pub f_value: u64,
}


fn roundtrip_msg14(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg14>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg15 {
    pub f_off: u64,
    pub f_name: u64,
    pub f_ts: u32,
    pub f_len: u32,
}


fn roundtrip_msg15(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg15>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg16<'a> {
    pub f_permanent: u32,
    pub f_version: bool,
    pub f_confirmed: &'a [u8],
    pub f_rc: &'a str,
    pub f_active: &'a str,
}


fn roundtrip_msg16(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg16>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg17<'a> {
    pub f_status: &'a str,
    pub f_version: &'a str,
    pub f_bootable: Option<u32>,
    pub f_buf: &'a str,
    pub f_image: i32,
    pub f_value: u32,
}


fn roundtrip_msg17(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg17>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg18<'a> {
    pub f_sha: u64,
    pub f_id: u64,
    pub f_active: bool,
    pub f_hash: &'a str,
}


fn roundtrip_msg18(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg18>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg19 {
    pub f_status: u32,
    pub f_buf: Option<u32>,
    pub f_name: u64,
}


fn roundtrip_msg19(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg19>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg20<'a> {
    pub f_rsn: u32,
    pub f_id: &'a [u8],
    pub f_group: i32,
    pub f_err: Option<u32>,
}


fn roundtrip_msg20(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg20>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg21<'a> {
    pub f_confirmed: bool,
    pub f_flags: &'a [u8],
    pub f_group: u64,
    pub f_version: &'a [u8],
}


fn roundtrip_msg21(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg21>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg22<'a> {
    pub f_rc: u64,
    pub f_off: &'a str,
    pub f_seq: u32,
    pub f_active: &'a str,
}


fn roundtrip_msg22(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg22>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg23 {
    pub f_buf: i32,
    pub f_msg: bool,
    pub f_data: bool,
    pub f_off: Option<u32>,
    pub f_count: i32,
}


fn roundtrip_msg23(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg23>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg24<'a> {
    pub f_msg: u64,
    pub f_count: &'a str,
    pub f_image: &'a str,
    pub f_slot: u32,
    pub f_err: &'a str,
    pub f_size: &'a [u8],
}


fn roundtrip_msg24(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg24>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg25<'a> {
    pub f_value: &'a str,
    pub f_msg: bool,
    pub f_buf: u32,
    pub f_off: &'a [u8],
    pub f_slot: &'a [u8],
    pub f_version: i32,
}


fn roundtrip_msg25(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg25>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg26<'a> {
    pub f_id: Option<u32>,
    pub f_slot: u32,
    pub f_confirmed: u64,
    pub f_seq: &'a [u8],
}


fn roundtrip_msg26(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg26>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg27<'a> {
    pub f_flags: i32,
    pub f_rsn: &'a [u8],
    pub f_version: Option<u32>,
    pub f_slot: i32,
    pub f_data: i32,
    pub f_status: i32,
}


fn roundtrip_msg27(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg27>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg28<'a> {
    pub f_ts: Option<u32>,
    pub f_upgrade: &'a str,
    pub f_mtu: u64,
}


fn roundtrip_msg28(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg28>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg29 {
    pub f_bootable: Option<u32>,
    pub f_seq: i32,
    pub f_err: u32,
}


fn roundtrip_msg29(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg29>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg30<'a> {
    pub f_seq: i32,
    pub f_off: u32,
    pub f_group: bool,
    pub f_msg: bool,
    pub f_slot: &'a str,
}


fn roundtrip_msg30(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg30>(input, out) }

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Msg31<'a> {
    pub f_permanent: bool,
    pub f_sha: u64,
    pub f_value: &'a str,
}


fn roundtrip_msg31(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg31>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    black_box(roundtrip_msg2(input, out));
    black_box(roundtrip_msg3(input, out));
    black_box(roundtrip_msg4(input, out));
    black_box(roundtrip_msg5(input, out));
    black_box(roundtrip_msg6(input, out));
    black_box(roundtrip_msg7(input, out));
    black_box(roundtrip_msg8(input, out));
    black_box(roundtrip_msg9(input, out));
    black_box(roundtrip_msg10(input, out));
    black_box(roundtrip_msg11(input, out));
    black_box(roundtrip_msg12(input, out));
    black_box(roundtrip_msg13(input, out));
    black_box(roundtrip_msg14(input, out));
    black_box(roundtrip_msg15(input, out));
    black_box(roundtrip_msg16(input, out));
    black_box(roundtrip_msg17(input, out));
    black_box(roundtrip_msg18(input, out));
    black_box(roundtrip_msg19(input, out));
    black_box(roundtrip_msg20(input, out));
    black_box(roundtrip_msg21(input, out));
    black_box(roundtrip_msg22(input, out));
    black_box(roundtrip_msg23(input, out));
    black_box(roundtrip_msg24(input, out));
    black_box(roundtrip_msg25(input, out));
    black_box(roundtrip_msg26(input, out));
    black_box(roundtrip_msg27(input, out));
    black_box(roundtrip_msg28(input, out));
    black_box(roundtrip_msg29(input, out));
    black_box(roundtrip_msg30(input, out));
    black_box(roundtrip_msg31(input, out));
    loop {}
}
