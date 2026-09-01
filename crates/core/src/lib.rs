#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![cfg_attr(not(feature = "std"), no_std)]

//! Core types and traits for working with keccak256 preimages.
//!
//! This crate defines the [`PreimageEntry`] (owned) and [`PreimageEntryRef`] (borrowed) types that
//! pair a keccak256 hash ([`Image`]) with its corresponding [`Preimage`] bytes, along with
//! provider traits ([`PreimagesProvider`] and [`PreimagesProviderMut`]) for looking up preimages
//! by their hash, and writer traits ([`PreimagesWriter`] and [`PreimagesWriterMut`]) for
//! persisting them.
//!
//! Concrete store and adapter implementations live in the [`alloy-preimages`] crate, which
//! re-exports everything defined here.
//!
//! [`alloy-preimages`]: https://docs.rs/alloy-preimages
//!
//! # Security
//!
//! Methods with an `_unchecked` suffix skip the `image == keccak256(preimage)` invariant check
//! in release builds (they `debug_assert!` in debug builds). Only feed them values that you have
//! computed or verified yourself — passing untrusted input through these APIs may yield entries
//! whose image and preimage disagree.

extern crate alloc;

/// A keccak256 hash digest.
pub type Image = alloy_primitives::B256;

/// The raw bytes whose keccak256 hash produces an [`Image`].
pub type Preimage = alloy_primitives::Bytes;

mod empty;
mod entry;
mod provider;
mod writer;

pub use empty::EmptyPreimages;
pub use entry::{PreimageEntry, PreimageEntryRef};
pub use provider::{
    BoxedPreimagesProvider, BoxedPreimagesProviderMut, PreimagesProvider, PreimagesProviderMut,
    WrapPreimagesProvider,
};
pub use writer::{PreimagesWriter, PreimagesWriterMut, WrapPreimagesWriter};
