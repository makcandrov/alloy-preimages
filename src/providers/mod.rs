//! Concrete [`PreimagesProvider`](crate::PreimagesProvider) implementations.
//!
//! The providers here fall into two groups:
//!
//! - **Terminal stores**: [`InMemoryPreimages`] (mutable, read + write storage),
//!   [`ImmutablePreimages`] (read-only storage backed by a sorted slice), and
//!   [`EmptyPreimages`] (always empty), which serve lookups directly from their own state.
//! - **Wrappers**: [`CachedProvider`], [`PreimagesCounter`], and [`PreimagesRecorder`], which add
//!   a layer of caching, instrumentation, or recording on top of another provider.
//! 
//! ```txt
//! PROVIDER METHODS — per-call latency on a store preloaded with N entries (lower is better)

//! nearest_lower_preimage
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1              10 ns                9 ns            17 ns
//!          10              20 ns               13 ns            28 ns
//!         100              36 ns               15 ns            40 ns
//!       1_000              54 ns               16 ns            59 ns
//!      10_000              76 ns               15 ns            83 ns
//!     100_000              97 ns               15 ns            83 ns
//!   1_000_000             142 ns               18 ns            73 ns
//!   4_000_000             187 ns               20 ns            64 ns
//!
//! nearest_upper_preimage
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1              15 ns               13 ns            22 ns
//!          10              21 ns               14 ns            30 ns
//!         100              36 ns               15 ns            41 ns
//!       1_000              54 ns               15 ns            64 ns
//!      10_000              75 ns               15 ns            85 ns
//!     100_000              95 ns               15 ns            85 ns
//!   1_000_000             156 ns               17 ns            75 ns
//!   4_000_000             193 ns               19 ns            63 ns
//!
//! exact_preimage
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1               7 ns                7 ns            12 ns
//!          10              17 ns                8 ns            21 ns
//!         100              33 ns                8 ns            36 ns
//!       1_000              51 ns                9 ns            54 ns
//!      10_000              70 ns                8 ns            74 ns
//!     100_000              88 ns                9 ns            69 ns
//!   1_000_000             136 ns               11 ns            57 ns
//!   4_000_000             159 ns               13 ns            48 ns
//!
//! is_empty
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1               0 ns                0 ns             0 ns
//!          10               0 ns                0 ns             0 ns
//!         100               0 ns                0 ns             0 ns
//!       1_000               0 ns                0 ns             0 ns
//!      10_000               0 ns                0 ns             0 ns
//!     100_000               0 ns                0 ns             0 ns
//!   1_000_000               0 ns                0 ns             0 ns
//!   4_000_000               0 ns                0 ns             0 ns
//!
//!
//! WRITER METHODS — total time to write N entries into a fresh store (lower is better)
//!
//! write_preimages
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1             100 ns                   -             0 ns
//!          10             300 ns                   -           200 ns
//!         100            3.70 us                   -          4.00 us
//!       1_000           71.00 us                   -         70.80 us
//!      10_000          920.70 us                   -        942.60 us
//!     100_000           12.38 ms                   -         12.86 ms
//!   1_000_000          316.35 ms                   -        465.97 ms
//!   4_000_000             1.83 s                   -           7.19 s
//!
//! write_preimage_entry
//!     entries  InMemoryPreimages  ImmutablePreimages  TieredPreimages
//!   -----------------------------------------------------------------
//!           1             100 ns                   -             0 ns
//!          10             200 ns                   -           200 ns
//!         100            3.80 us                   -          3.90 us
//!       1_000           70.10 us                   -         70.20 us
//!      10_000          929.20 us                   -        952.50 us
//!     100_000           12.39 ms                   -         13.47 ms
//!   1_000_000          335.48 ms                   -        455.72 ms
//!   4_000_000             1.83 s                   -           7.34 s
//! ```

mod cached;
pub use cached::{CachedProvider, PreimagesCache, PreimagesCacheInit};

mod counter;
pub use counter::PreimagesCounter;

mod empty;
pub use empty::EmptyPreimages;

mod immutable;
pub use immutable::ImmutablePreimages;

mod memory;
pub use memory::InMemoryPreimages;

mod recorder;
pub use recorder::PreimagesRecorder;

mod tiered;
pub use tiered::{TieredPreimages, DEFAULT_FREEZE_THRESHOLD, DEFAULT_SAFETY_DISTANCE};
