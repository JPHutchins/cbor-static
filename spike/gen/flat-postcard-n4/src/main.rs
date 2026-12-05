#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;


#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Msg0<'a> {
    pub f_value: bool,
    pub f_buf: bool,
    #[serde(borrow, with = "serde_bytes")] pub f_confirmed: &'a [u8],
    #[serde(borrow, with = "serde_bytes")] pub f_len: &'a [u8],
    pub f_rsn: i32,
    pub f_name: bool,
}


fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize {
    postcard::from_bytes::<Msg0>(input)
        .ok()
        .and_then(|m| postcard::to_slice(&m, out).ok().map(|s| s.len()))
        .unwrap_or(0)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Msg1 {
    pub f_count: u32,
    pub f_err: i32,
    pub f_status: u32,
    pub f_value: bool,
}


fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize {
    postcard::from_bytes::<Msg1>(input)
        .ok()
        .and_then(|m| postcard::to_slice(&m, out).ok().map(|s| s.len()))
        .unwrap_or(0)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Msg2<'a> {
    pub f_data: u64,
    pub f_bootable: &'a str,
    #[serde(borrow, with = "serde_bytes")] pub f_msg: &'a [u8],
}


fn roundtrip_msg2(input: &[u8], out: &mut [u8]) -> usize {
    postcard::from_bytes::<Msg2>(input)
        .ok()
        .and_then(|m| postcard::to_slice(&m, out).ok().map(|s| s.len()))
        .unwrap_or(0)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Msg3<'a> {
    pub f_count: Option<u32>,
    pub f_mtu: bool,
    pub f_upgrade: &'a str,
    pub f_bootable: Option<u32>,
}


fn roundtrip_msg3(input: &[u8], out: &mut [u8]) -> usize {
    postcard::from_bytes::<Msg3>(input)
        .ok()
        .and_then(|m| postcard::to_slice(&m, out).ok().map(|s| s.len()))
        .unwrap_or(0)
}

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
