#![cfg_attr(not(test), warn(unused_crate_dependencies))]

//! Traits and types for working with keccak256 preimages.
//!
//! This crate defines the [`PreimageEntry`] (owned) and [`PreimageEntryRef`] (borrowed) types that
//! pair a keccak256 hash ([`Image`]) with its corresponding [`Preimage`] bytes, along with
//! provider traits ([`PreimagesProvider`] and [`PreimagesProviderMut`]) for looking up preimages
//! by their hash, and writer traits ([`PreimagesWriter`] and [`PreimagesWriterMut`]) for
//! persisting them.
//!
//! # Security
//!
//! Methods with an `_unchecked` suffix skip the `image == keccak256(preimage)` invariant check
//! in release builds (they `debug_assert!` in debug builds). Only feed them values that you have
//! computed or verified yourself — passing untrusted input through these APIs may yield entries
//! whose image and preimage disagree.

/// A keccak256 hash digest.
pub type Image = alloy_primitives::B256;

/// The raw bytes whose keccak256 hash produces an [`Image`].
pub type Preimage = alloy_primitives::Bytes;

mod entry;
pub use entry::{PreimageEntry, PreimageEntryRef};

mod provider;
pub use provider::{
    BoxedPreimagesProvider, BoxedPreimagesProviderMut, PreimagesProvider, PreimagesProviderMut,
    WrapPreimagesProvider,
};

pub mod providers;

mod writer;
pub use writer::{PreimagesWriter, PreimagesWriterMut, WrapPreimagesWriter};
