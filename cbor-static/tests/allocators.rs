//! Containers decoded into a chosen allocator: every block a `Vec<T, A>`, a `Box<T, A>` or a
//! `#[cbor(bytes)] Vec<u8, A>` field takes comes from `A`, goes back to `A` whether decoding
//! completes or fails partway, and is refused as `OutOfMemory` when `A` refuses it. Each pool
//! counts per thread the blocks it gave and took back and the instances alive, and holds a mark its
//! `Default` sets, which every call checks, so a pool read from the wrong bytes fails loudly.
#![cfg(feature = "alloc")]
#![allow(unsafe_code)]

use std::alloc::{AllocError, Allocator, Global, Layout};
use std::cell::Cell;
use std::ptr::NonNull;

use cbor_static::{Cbor, Decode, ErrorKind, RawEntry, from_sequence, from_slice, to_vec};

const MARK: u64 = 0x5eed_cafe_f00d_beef;

thread_local! {
    static GIVEN: [Cell<usize>; 2] = const { [Cell::new(0), Cell::new(0)] };
    static TAKEN: [Cell<usize>; 2] = const { [Cell::new(0), Cell::new(0)] };
    static MADE: [Cell<usize>; 2] = const { [Cell::new(0), Cell::new(0)] };
    static DROPPED: [Cell<usize>; 2] = const { [Cell::new(0), Cell::new(0)] };
}

fn bump(counts: &'static std::thread::LocalKey<[Cell<usize>; 2]>, pool: usize) {
    counts.with(|counts| counts[pool].set(counts[pool].get() + 1));
}

#[derive(Debug)]
struct Pool<const POOL: usize> {
    mark: u64,
}

impl<const POOL: usize> Default for Pool<POOL> {
    fn default() -> Self {
        bump(&MADE, POOL);
        Self { mark: MARK }
    }
}

impl<const POOL: usize> Drop for Pool<POOL> {
    fn drop(&mut self) {
        bump(&DROPPED, POOL);
    }
}

unsafe impl<const POOL: usize> Allocator for Pool<POOL> {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        assert_eq!(self.mark, MARK);
        bump(&GIVEN, POOL);
        Global.allocate(layout)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        assert_eq!(self.mark, MARK);
        bump(&TAKEN, POOL);
        unsafe { Global.deallocate(ptr, layout) };
    }
}

type Arena = Pool<0>;
type Spare = Pool<1>;

#[derive(Debug)]
struct Refusing {
    mark: u64,
}

impl Default for Refusing {
    fn default() -> Self {
        Self { mark: MARK }
    }
}

unsafe impl Allocator for Refusing {
    fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
        assert_eq!(self.mark, MARK);
        Err(AllocError)
    }

    unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {
        unreachable!("a refusing allocator has no block to take back");
    }
}

/// What each pool did while `run` ran.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pooled {
    blocks_given: usize,
    blocks_taken: usize,
    made: usize,
    dropped: usize,
}

fn counted(run: impl FnOnce()) -> [Pooled; 2] {
    let counts = || {
        [&GIVEN, &TAKEN, &MADE, &DROPPED]
            .map(|counts| counts.with(|counts| [0, 1].map(|pool| counts[pool].get())))
    };
    let before = counts();
    run();
    let after = counts();
    [0, 1].map(|pool| Pooled {
        blocks_given: after[0][pool] - before[0][pool],
        blocks_taken: after[1][pool] - before[1][pool],
        made: after[2][pool] - before[2][pool],
        dropped: after[3][pool] - before[3][pool],
    })
}

/// What the arena did while `input` decoded as a `T`, which was then dropped.
fn arena_decoding<'de, T: Decode<'de>>(input: &'de [u8]) -> Pooled {
    counted(|| drop(from_slice::<T>(input).expect("decodes")))[0]
}

/// What the arena did while decoding `input` as a `T` failed with `kind`.
fn arena_failing<'de, T: Decode<'de>>(input: &'de [u8], kind: ErrorKind) -> Pooled {
    counted(|| {
        assert_eq!(
            from_slice::<T>(input).map(drop).map_err(|e| e.kind),
            Err(kind)
        );
    })[0]
}

/// Every block and instance the arena made, it took back, and it gave at least one block.
fn balanced(pooled: &Pooled) {
    assert!(pooled.blocks_given > 0);
    assert_eq!(
        (pooled.blocks_taken, pooled.dropped),
        (pooled.blocks_given, pooled.made)
    );
}

#[derive(Cbor, Debug, PartialEq)]
struct Values {
    values: Vec<u32, Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
struct Boxed {
    boxed: Box<[u16; 2], Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
struct MaybeBoxed {
    boxed: Option<Box<[u16; 2], Arena>>,
}

#[derive(Cbor, Debug, PartialEq)]
struct Blob {
    #[cbor(bytes)]
    blob: Vec<u8, Arena>,
}

#[derive(Cbor, Debug)]
struct Rest<'a> {
    id: u8,
    #[cbor(other)]
    rest: Vec<RawEntry<'a>, Arena>,
}

#[derive(Cbor, Debug)]
struct RestWithin<'a> {
    id: u8,
    #[cbor(other, max_len = 2)]
    rest: Vec<RawEntry<'a>, Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
struct Lengths {
    #[cbor(max_len = 2)]
    at_most: Vec<u8, Arena>,
    #[cbor(min_len = 1)]
    at_least: Vec<u8, Arena>,
    #[cbor(bytes, min_len = 1, max_len = 2)]
    between: Vec<u8, Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
struct Nested {
    #[expect(
        clippy::vec_box,
        reason = "each element's own block is what the release counts"
    )]
    nested: Vec<Box<u8, Arena>, Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
struct Pair {
    label: i64,
    flag: bool,
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
struct Pairs {
    method: u8,
    #[cbor(flatten)]
    pairs: Vec<Pair, Arena>,
}

#[derive(Cbor, Debug, PartialEq)]
struct Mixed {
    values: Vec<u8, Arena>,
    boxed: Box<u8, Spare>,
    global: Vec<u8>,
}

macro_rules! from_the_arena {
    ($($name:ident: $type:ty, $input:expr;)*) => {$(
        #[test]
        fn $name() {
            balanced(&arena_decoding::<$type>($input));
        }
    )*};
}

from_the_arena! {
    a_vec_takes_its_elements_from_the_arena: Values, b"\xa1\x66values\x82\x01\x02";
    a_box_takes_its_value_from_the_arena: Boxed, b"\xa1\x65boxed\x82\x01\x02";
    an_optional_box_takes_its_value_from_the_arena: MaybeBoxed, b"\xa1\x65boxed\x82\x01\x02";
    bytes_take_their_copy_from_the_arena: Blob, b"\xa1\x64blob\x5f\x41\x01\x42\x02\x03\xff";
    captured_entries_take_their_room_from_the_arena: Rest, b"\xa2\x62id\x07\x01\x02";
    entries_captured_within_a_limit_take_their_room_from_the_arena: RestWithin, b"\xa2\x62id\x07\x01\x02";
    bounded_lengths_take_their_room_from_the_arena: Lengths, b"\xa3\x67at_most\x81\x01\x68at_least\x81\x02\x67between\x41\x03";
}

#[derive(Cbor, Debug)]
struct RefusedBlob {
    #[cbor(bytes)]
    blob: Vec<u8, Refusing>,
}

#[derive(Cbor, Debug)]
struct RefusedRest<'a> {
    #[cbor(other)]
    rest: Vec<RawEntry<'a>, Refusing>,
}

#[derive(Cbor, Debug)]
struct RefusedRestWithin<'a> {
    #[cbor(other, max_len = 2)]
    rest: Vec<RawEntry<'a>, Refusing>,
}

#[derive(Cbor, Debug)]
struct RefusedAtMost {
    #[cbor(max_len = 2)]
    values: Vec<u8, Refusing>,
}

#[derive(Cbor, Debug)]
struct RefusedAtLeast {
    #[cbor(min_len = 1)]
    values: Vec<u8, Refusing>,
}

#[derive(Cbor, Debug)]
struct RefusedBetween {
    #[cbor(bytes, min_len = 1, max_len = 2)]
    blob: Vec<u8, Refusing>,
}

macro_rules! refused {
    ($($name:ident: $type:ty, $input:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(
                from_slice::<$type>($input).map(drop).map_err(|e| e.kind),
                Err(ErrorKind::OutOfMemory)
            );
        }
    )*};
}

refused! {
    a_vec_the_allocator_refuses_is_out_of_memory: Vec<u32, Refusing>, b"\x81\x01";
    a_box_the_allocator_refuses_is_out_of_memory: Box<u32, Refusing>, b"\x01";
    bytes_the_allocator_refuses_are_out_of_memory: RefusedBlob, b"\xa1\x64blob\x41\x01";
    captured_entries_the_allocator_refuses_are_out_of_memory: RefusedRest, b"\xa1\x01\x02";
    entries_within_a_limit_the_allocator_refuses_are_out_of_memory: RefusedRestWithin, b"\xa1\x01\x02";
    a_bounded_vec_the_allocator_refuses_is_out_of_memory: RefusedAtMost, b"\xa1\x66values\x81\x01";
    a_vec_with_a_least_length_the_allocator_refuses_is_out_of_memory: RefusedAtLeast, b"\xa1\x66values\x81\x01";
    bounded_bytes_the_allocator_refuses_are_out_of_memory: RefusedBetween, b"\xa1\x64blob\x41\x01";
}

macro_rules! released {
    ($($name:ident: $type:ty, $input:expr => $kind:ident;)*) => {$(
        #[test]
        fn $name() {
            balanced(&arena_failing::<$type>($input, ErrorKind::$kind));
        }
    )*};
}

released! {
    a_box_failing_midway_gives_its_room_back: Boxed, b"\xa1\x65boxed\x82\x01\xf5" => TypeMismatch;
    an_optional_box_failing_midway_gives_its_room_back: MaybeBoxed, b"\xa1\x65boxed\x82\x01\xf5" => TypeMismatch;
    a_vec_of_boxes_failing_midway_gives_every_block_back: Nested, b"\xa1\x66nested\x83\x01\x02\xf5" => TypeMismatch;
    bytes_failing_midway_give_their_copy_back: Blob, b"\xa1\x64blob\x5f\x41\x01\x61\x02\xff" => NotWellFormed;
}

#[test]
fn an_array_too_long_to_count_makes_no_allocator() {
    assert_eq!(
        arena_failing::<Vec<u8, Arena>>(
            b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff",
            ErrorKind::LimitExceeded
        ),
        Pooled {
            blocks_given: 0,
            blocks_taken: 0,
            made: 0,
            dropped: 0
        }
    );
}

#[test]
fn a_flattened_vec_takes_its_groups_from_the_arena() {
    balanced(
        &counted(|| {
            let pairs: Pairs = from_sequence(b"\x01\x02\xf5\x03\xf4").expect("decodes");
            assert_eq!(
                pairs.pairs.as_slice(),
                [
                    Pair {
                        label: 2,
                        flag: true
                    },
                    Pair {
                        label: 3,
                        flag: false
                    }
                ]
            );
        })[0],
    );
}

#[test]
fn an_absent_flattened_vec_is_empty() {
    let pairs: Pairs = from_sequence(b"\x01").expect("decodes");
    assert_eq!(pairs.pairs.as_slice(), []);
}

#[test]
fn a_box_from_an_allocator_with_state_round_trips() {
    const INPUT: &[u8] = b"\xa1\x65boxed\x82\x01\x02";
    assert_eq!(
        counted(|| {
            let boxed: Boxed = from_slice(INPUT).expect("decodes");
            assert_eq!(*boxed.boxed, [1, 2]);
            assert_eq!(to_vec(&boxed).expect("encodes"), INPUT);
        })[0],
        Pooled {
            blocks_given: 1,
            blocks_taken: 1,
            made: 1,
            dropped: 1
        }
    );
}

#[test]
fn a_zero_sized_box_takes_no_block() {
    assert_eq!(
        arena_decoding::<Box<(), Arena>>(b"\xf6"),
        Pooled {
            blocks_given: 0,
            blocks_taken: 0,
            made: 1,
            dropped: 1
        }
    );
}

#[test]
fn fields_of_two_allocators_each_take_from_their_own() {
    let [arena, spare] = counted(|| {
        let mixed: Mixed =
            from_slice(b"\xa3\x66values\x81\x01\x65boxed\x02\x66global\x81\x03").expect("decodes");
        assert_eq!(
            (
                mixed.values.as_slice(),
                *mixed.boxed,
                mixed.global.as_slice()
            ),
            (&[1][..], 2, &[3][..])
        );
    });
    balanced(&arena);
    balanced(&spare);
}

/// An allocator the decoder cannot make: a handle borrowed from its owner.
struct Borrowed<'a>(&'a Spare);

unsafe impl Allocator for Borrowed<'_> {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.0.allocate(layout)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.0.deallocate(ptr, layout) };
    }
}

#[test]
fn containers_from_an_allocator_without_default_encode() {
    let owner = Spare::default();
    let mut values = Vec::new_in(Borrowed(&owner));
    values.extend([1u8, 2]);
    assert_eq!(
        (
            to_vec(&values).expect("encodes"),
            to_vec(&Box::new_in(3u8, Borrowed(&owner))).expect("encodes")
        ),
        (b"\x82\x01\x02".to_vec(), b"\x03".to_vec())
    );
}
