#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;


#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(minicbor::Encode, minicbor::Decode)]
#[cbor(map)]
pub struct Msg0<'a> {
    #[n(0)] pub f_value: bool,
    #[n(1)] pub f_buf: bool,
    #[b(2)] #[cbor(with = "minicbor::bytes")] pub f_confirmed: &'a [u8],
    #[b(3)] #[cbor(with = "minicbor::bytes")] pub f_len: &'a [u8],
    #[n(4)] pub f_rsn: i32,
    #[n(5)] pub f_name: bool,
}


fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize {
    minicbor::decode::<Msg0>(input)
        .ok()
        .and_then(|m| { let mut c = minicbor::encode::write::Cursor::new(out); minicbor::encode(&m, &mut c).ok().map(|()| c.position()) })
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    loop {}
}
