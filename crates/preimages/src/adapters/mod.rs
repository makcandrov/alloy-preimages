//! Adapters: providers that wrap another provider to add a layer of behaviour, rather than
//! holding entries of their own.
//!
//! - [`CachedProvider`] — pairs a provider with a [`PreimagesCache`] that can answer lookups
//!   before they reach the provider.
//! - [`CountingProvider`] — counts the lookups forwarded to the inner provider.
//! - [`RecordingProvider`] — records every entry the inner provider returns, materializing a lazy
//!   or remote source into a local snapshot.
//!
//! See [`stores`](crate::stores) for providers that own their entries.

mod cached;
mod counting;
mod recording;

pub use cached::{CachedProvider, PreimagesCache, PreimagesCacheInit};
pub use counting::CountingProvider;
pub use recording::RecordingProvider;
