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

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    loop {}
}
