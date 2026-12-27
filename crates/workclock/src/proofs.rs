// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Kani proofs of the block arithmetic (docs/adr/0025). Run with `cargo kani`.
//!
//! Each proof compares a function with the definition of its result at one
//! arbitrary instant, so it holds at every instant.

use jiff::Timestamp;

use crate::engine::{subtract, union, Block};

/// Any instant jiff can represent, both ends included.
fn any_instant() -> Timestamp {
    // Unlike `new`, `constant` builds no error, which is costly to model. It
    // panics on a bad value, so Kani also checks that these ranges are valid.
    let (second, nanosecond): (i64, i32) = (kani::any(), kani::any());
    kani::assume(Timestamp::MIN.as_second() <= second);
    kani::assume(second <= Timestamp::MAX.as_second());
    kani::assume((0..1_000_000_000).contains(&nanosecond));
    Timestamp::constant(second, nanosecond)
}

fn any_block() -> Block {
    let block = Block {
        start: any_instant(),
        end: any_instant(),
    };
    kani::assume(block.start < block.end);
    block
}

/// Any `N` blocks, in any order.
fn any_blocks<const N: usize>() -> [Block; N] {
    std::array::from_fn(|_| any_block())
}

fn covers(blocks: &[Block], at: Timestamp) -> bool {
    blocks
        .iter()
        .any(|block| block.start <= at && at < block.end)
}

/// Whether the blocks are non-empty, in order and do not overlap or touch.
fn merged(blocks: &[Block]) -> bool {
    blocks.iter().all(|block| block.start < block.end)
        && blocks.windows(2).all(|pair| pair[0].end < pair[1].start)
}

#[kani::proof]
fn clipped_is_the_intersection() {
    let (start, end, lo, hi) = (any_instant(), any_instant(), any_instant(), any_instant());
    let at = any_instant();
    let clipped = Block::clipped(start, end, lo, hi);
    assert!(clipped.is_none_or(|block| block.start < block.end));
    assert_eq!(
        clipped.is_some_and(|block| block.start <= at && at < block.end),
        start <= at && at < end && lo <= at && at < hi
    );
}

fn check_union<const N: usize>() {
    let mut blocks = any_blocks::<N>().to_vec();
    let at = any_instant();
    let covered = covers(&blocks, at);
    union(&mut blocks);
    assert!(merged(&blocks));
    assert_eq!(covers(&blocks, at), covered);
}

fn check_subtract<const ON: usize, const OFF: usize>() {
    let (on, off) = (any_blocks::<ON>(), any_blocks::<OFF>());
    kani::assume(merged(&on) && merged(&off));
    let at = any_instant();
    let left = subtract(&on, &off);
    assert!(merged(&left));
    assert_eq!(covers(&left, at), covers(&on, at) && !covers(&off, at));
}

#[kani::proof]
#[kani::unwind(3)]
fn union_of_up_to_one_block() {
    check_union::<0>();
    check_union::<1>();
}

#[kani::proof]
#[kani::unwind(4)]
fn union_of_two_blocks() {
    check_union::<2>();
}

#[kani::proof]
#[kani::unwind(5)]
fn union_of_three_blocks() {
    check_union::<3>();
}

#[kani::proof]
#[kani::unwind(3)]
fn subtract_with_an_empty_list() {
    check_subtract::<0, 0>();
    check_subtract::<0, 1>();
    check_subtract::<1, 0>();
}

#[kani::proof]
#[kani::unwind(4)]
fn subtract_one_block_from_one() {
    check_subtract::<1, 1>();
}

#[kani::proof]
#[kani::unwind(5)]
fn subtract_two_blocks_from_one() {
    check_subtract::<1, 2>();
}

#[kani::proof]
#[kani::unwind(5)]
fn subtract_one_block_from_two() {
    check_subtract::<2, 1>();
}

#[kani::proof]
#[kani::unwind(6)]
fn subtract_two_blocks_from_two() {
    check_subtract::<2, 2>();
}
