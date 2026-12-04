use core::alloc::{AllocError, Allocator, Layout};
use core::ptr::NonNull;

struct Arena;

unsafe impl Allocator for &Arena {
    fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
        Err(AllocError)
    }

    unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
}

#[derive(cbor_static::Decode)]
struct Frame<'a> {
    values: Vec<u16, &'a Arena>,
}

fn main() {}
