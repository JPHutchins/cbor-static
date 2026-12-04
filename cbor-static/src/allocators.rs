#![forbid(unsafe_code)]
//! Decoding into containers that use a chosen allocator, behind feature `alloc`. This module holds
//! no items.
//!
//! A `Vec<T, A>`, a `Box<T, A>` and a `#[cbor(bytes)]` `Vec<u8, A>` decode for any
//! `A: Allocator + Default`, under `max_len`, `min_len` and `other` too: each block they take comes
//! from `A::default()`, goes back to it should decoding fail, and is
//! [`crate::ErrorKind::OutOfMemory`] when it refuses.
//!
//! ```
//! use core::alloc::{AllocError, Allocator, Layout};
//! use core::ptr::NonNull;
//! use core::sync::atomic::{AtomicUsize, Ordering};
//! use std::alloc::Global;
//!
//! static BLOCKS: AtomicUsize = AtomicUsize::new(0);
//!
//! #[derive(Default)]
//! struct Pool;
//!
//! unsafe impl Allocator for Pool {
//!     fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
//!         BLOCKS.fetch_add(1, Ordering::Relaxed);
//!         Global.allocate(layout)
//!     }
//!
//!     unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
//!         BLOCKS.fetch_sub(1, Ordering::Relaxed);
//!         unsafe { Global.deallocate(ptr, layout) }
//!     }
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Frame {
//!     values: Vec<u16, Pool>,
//!     #[cbor(bytes)]
//!     payload: Vec<u8, Pool>,
//!     detail: Box<u32, Pool>,
//! }
//!
//! let frame: Frame = cbor_static::from_slice(b"\xa3\x66values\x81\x01\x67payload\x41\x02\x66detail\x03")?;
//! assert_eq!(BLOCKS.load(Ordering::Relaxed), 3);
//! assert_eq!(*frame.detail, 3);
//! drop(frame);
//! assert_eq!(BLOCKS.load(Ordering::Relaxed), 0);
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A `String` has no allocator parameter, and a `BTreeMap`'s is not stable, so both stay on the
//! global heap. An allocator that is a value the decoder cannot make, such as an arena borrowed for
//! one request, is tracked in [#125](https://github.com/JPHutchins/cbor-static/issues/125); it
//! does not decode:
//!
//! ```compile_fail,E0277
//! use core::alloc::{AllocError, Allocator, Layout};
//! use core::ptr::NonNull;
//!
//! struct Arena;
//!
//! unsafe impl Allocator for &Arena {
//!     fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
//!         Err(AllocError)
//!     }
//!
//!     unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
//! }
//!
//! let _ = cbor_static::from_slice::<Vec<u8, &Arena>>(b"\x80");
//! ```
//!
//! A derived type names its allocator: one generic over it does not decode, since the derive bounds
//! each type parameter by the codec, as serde does.
//!
//! ```compile_fail,E0277
//! use core::alloc::Allocator;
//!
//! #[derive(cbor_static::Decode)]
//! struct Frame<A: Allocator + Default> {
//!     values: Vec<u16, A>,
//! }
//!
//! let _ = cbor_static::from_slice::<Frame<std::alloc::Global>>(b"\xa1\x66values\x80");
//! ```
