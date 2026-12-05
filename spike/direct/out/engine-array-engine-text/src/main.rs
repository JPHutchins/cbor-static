#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;

fn engine<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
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
fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize { engine::<Msg0>(input, out) }

#[derive(cbor_static::Cbor)]
pub struct Msg1 {
    #[serde(rename = "count")] pub f_count: u32,
    #[serde(rename = "err")] pub f_err: i32,
    #[serde(rename = "status")] pub f_status: u32,
    #[serde(rename = "value")] pub f_value: bool,
}
fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize { engine::<Msg1>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    loop {}
}
