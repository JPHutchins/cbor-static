#![no_std]
#![no_main]

use core::hint::black_box;

$allocator

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

pub struct Pool {
    base: usize,
}

impl Default for Pool {
    fn default() -> Self {
        Self { base: black_box(0x2000_4000) }
    }
}

unsafe impl core::alloc::Allocator for Pool {
    fn allocate(&self, layout: core::alloc::Layout) -> Result<core::ptr::NonNull<[u8]>, core::alloc::AllocError> {
        core::ptr::NonNull::new(black_box((self.base as *mut u8, layout)).0)
            .map(|room| core::ptr::NonNull::slice_from_raw_parts(room, layout.size()))
            .ok_or(core::alloc::AllocError)
    }

    unsafe fn deallocate(&self, ptr: core::ptr::NonNull<u8>, layout: core::alloc::Layout) {
        black_box((self.base, ptr, layout));
    }
}

#[derive(cbor_static::Cbor)]
pub struct Every<'a> {
    pub values: alloc::vec::Vec<u32>,
    pub name: alloc::string::String,
    #[cbor(bytes)]
    pub blob: alloc::vec::Vec<u8>,
    pub boxed: alloc::boxed::Box<u32>,
    pub bounded: cbor_static::Bounded<alloc::string::String, 8>,
    pub pooled: alloc::vec::Vec<u32, Pool>,
    #[cbor(bytes)]
    pub pooled_blob: alloc::vec::Vec<u8, Pool>,
    pub pooled_box: alloc::boxed::Box<u32, Pool>,
    #[cbor(other)]
    pub rest: alloc::vec::Vec<cbor_static::RawEntry<'a>>,
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    if let Ok(every) = cbor_static::from_slice::<Every>(input) {
        black_box(cbor_static::to_vec(&every).map_or(0, |encoded| encoded.len()));
        black_box(cbor_static::to_vec_in(&every, alloc::alloc::Global).map_or(0, |encoded| encoded.len()));
    }
    loop {}
}
