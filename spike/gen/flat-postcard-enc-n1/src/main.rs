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


#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    let value: &Msg0 = unsafe { &*(black_box(0x2000_2000usize) as *const Msg0) };
    black_box(postcard::to_slice(value, out).ok().map(|s| s.len()));
    loop {}
}
