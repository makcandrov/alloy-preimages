//! Terminal preimage stores: providers that own their entries and answer lookups directly from
//! their own state.
//!
//! - [`InMemoryPreimages`] — mutable, [`BTreeMap`](alloc::collections::BTreeMap)-backed, read +
//!   write.
//! - [`ImmutablePreimages`] — read-only, backed by a sorted slice and a prefix jump table; the
//!   fastest lookups, but cannot be written to.
//! - [`TieredPreimages`] — an [`InMemoryPreimages`] write buffer periodically folded into an
//!   [`ImmutablePreimages`] snapshot, keeping lookup latency roughly flat as the store grows.
//! - [`EmptyPreimages`] — always empty; re-exported from
//!   [`alloy_preimages_core`](alloy_preimages_core::EmptyPreimages).
//!
//! The [repository README] summarizes which one to reach for at which size; run
//! `cargo bench --bench providers` for the measurements behind it.
//!
//! [repository README]: https://github.com/makcandrov/alloy-preimages#benchmarks
//!
//! See [`adapters`](crate::adapters) for providers that wrap another provider instead.

pub use alloy_preimages_core::EmptyPreimages;

mod immutable;
mod memory;
mod tiered;

pub use immutable::ImmutablePreimages;
pub use memory::InMemoryPreimages;
pub use tiered::{DEFAULT_FREEZE_THRESHOLD, DEFAULT_SAFETY_DISTANCE, TieredPreimages};
