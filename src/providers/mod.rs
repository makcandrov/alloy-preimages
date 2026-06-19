//! Concrete [`PreimagesProvider`](crate::PreimagesProvider) implementations.
//!
//! The providers here fall into two groups:
//!
//! - **Terminal stores**: [`InMemoryPreimages`] (mutable, read + write storage),
//!   [`ImmutableInMemoryPreimages`] (read-only storage backed by a sorted slice), and
//!   [`EmptyPreimages`] (always empty), which serve lookups directly from their own state.
//! - **Wrappers**: [`CachedProvider`], [`PreimagesCounter`], and [`PreimagesRecorder`], which add
//!   a layer of caching, instrumentation, or recording on top of another provider.

mod cached;
pub use cached::{CachedProvider, PreimagesCache, PreimagesCacheInit};

mod counter;
pub use counter::PreimagesCounter;

mod empty;
pub use empty::EmptyPreimages;

mod immutable;
pub use immutable::ImmutableInMemoryPreimages;

mod memory;
pub use memory::InMemoryPreimages;

mod recorder;
pub use recorder::PreimagesRecorder;
