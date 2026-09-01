#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![cfg_attr(not(feature = "std"), no_std)]
#![doc = include_str!("../../../README.md")]

//! Traits, types and store implementations for working with keccak256 preimages.
//!
//! This crate re-exports everything from [`alloy-preimages-core`] — the [`PreimageEntry`] /
//! [`PreimageEntryRef`] types and the [`PreimagesProvider`] / [`PreimagesWriter`] trait families —
//! and adds concrete implementations in two groups:
//!
//! - [`stores`]: terminal providers that own their entries and answer lookups from their own
//!   state, such as [`InMemoryPreimages`](stores::InMemoryPreimages).
//! - [`adapters`]: providers that wrap another provider to add caching, instrumentation or
//!   recording, such as [`CachedProvider`](adapters::CachedProvider).
//!
//! Depend on [`alloy-preimages-core`] directly if you only need the types and traits — it is
//! `no_std` and carries no implementations.
//!
//! [`alloy-preimages-core`]: https://docs.rs/alloy-preimages-core
//!
//! # Security
//!
//! Methods with an `_unchecked` suffix skip the `image == keccak256(preimage)` invariant check
//! in release builds (they `debug_assert!` in debug builds). Only feed them values that you have
//! computed or verified yourself — passing untrusted input through these APIs may yield entries
//! whose image and preimage disagree.

extern crate alloc;

pub use alloy_preimages_core::*;

pub mod adapters;
pub mod stores;
