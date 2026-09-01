//! Comparative benchmarks of the concrete preimage store implementations.
//!
//! Output is a set of matrices: one table per trait method, with one row per input size and
//! one column per implementation. A `-` cell means the implementation does not provide that
//! method (e.g. `ImmutablePreimages` is not a writer).
//!
//! ## Adding a new implementation
//!
//! 1. Add its display name to [`IMPLS`] (this fixes the column order).
//! 2. In `main`, call `bench_provider::<T>(name, ..)` for any `PreimagesProvider`, and
//!    `bench_writer::<T>(name, ..)` for any `PreimagesWriterMut`. Omit a call when the trait is
//!    not implemented and its cells are rendered as `-` automatically.

use std::{
    collections::HashMap,
    fmt::Debug,
    hint::black_box,
    time::{Duration, Instant},
};

use alloy_preimages::{
    Image, PreimageEntry, PreimagesProvider, PreimagesWriterMut,
    stores::{ImmutablePreimages, InMemoryPreimages, TieredPreimages},
};
use alloy_primitives::{Bytes, keccak256};

/// Column order for every table. Add new implementations here.
const IMPLS: &[&str] = &["InMemoryPreimages", "ImmutablePreimages", "TieredPreimages"];

/// Store sizes (number of entries) probed by each benchmark, smallest to largest.
///
/// Deliberately not multiples of `TieredPreimages`' freeze threshold, so its buffer tier is
/// partially full (the realistic steady state) rather than empty.
const SIZES: &[usize] = &[1, 10, 100, 1_000, 10_000, 100_000, 1_000_000, 4_000_000];

/// Number of distinct lookups timed per read measurement.
const PROBE_COUNT: usize = 1_024;

/// Timed rounds per measurement; the fastest round is reported (least noise).
const ROUNDS: u32 = 8;

/// Untimed rounds run before measurement to warm caches and the branch predictor.
const WARMUP: u32 = 3;

/// Read-trait methods, in display order.
const PROVIDER_METHODS: &[&str] = &[
    "nearest_lower_preimage",
    "nearest_upper_preimage",
    "exact_preimage",
    "is_empty",
];

/// Write-trait methods, in display order.
const WRITER_METHODS: &[&str] = &["write_preimages", "write_preimage_entry"];

/// `(method, size, impl) -> measured duration`. Missing keys render as `-`.
type Table = HashMap<(&'static str, usize, &'static str), Duration>;

fn main() {
    eprintln!(
        "Building {} datasets (largest: {} entries)...",
        SIZES.len(),
        group_digits(*SIZES.last().unwrap())
    );
    let datasets: Vec<Dataset> = SIZES
        .iter()
        .map(|&n| {
            eprintln!("  dataset {} entries", group_digits(n));
            Dataset::new(n)
        })
        .collect();
    eprintln!("Datasets ready.\n");
    let mut table = Table::new();

    // --- Register implementations under test ---------------------------------
    bench_provider::<InMemoryPreimages>("InMemoryPreimages", &datasets, &mut table);
    bench_provider::<ImmutablePreimages>("ImmutablePreimages", &datasets, &mut table);
    bench_provider::<TieredPreimages>("TieredPreimages", &datasets, &mut table);

    bench_writer::<InMemoryPreimages>("InMemoryPreimages", &datasets, &mut table);
    bench_writer::<TieredPreimages>("TieredPreimages", &datasets, &mut table);
    // `ImmutablePreimages` is read-only: no writer benchmark, cells stay `-`.
    // -------------------------------------------------------------------------

    println!(
        "\nPROVIDER METHODS — per-call latency on a store preloaded with N entries (lower is better)\n"
    );
    for method in PROVIDER_METHODS {
        render(method, &table);
    }

    println!(
        "\nWRITER METHODS — total time to write N entries into a fresh store (lower is better)\n"
    );
    for method in WRITER_METHODS {
        render(method, &table);
    }
}

/// Times every read method for one implementation across all dataset sizes.
fn bench_provider<P>(name: &'static str, datasets: &[Dataset], table: &mut Table)
where
    P: PreimagesProvider + FromIterator<PreimageEntry>,
    P::Error: Debug,
{
    let start = Instant::now();
    eprintln!("[provider] {name}: starting");
    for data in datasets {
        let store: P = data.entries.iter().cloned().collect();
        let probes = &data.probes;
        let ops = probes.len() as u64;

        let lower = measure(ops, || {
            for p in probes {
                black_box(store.nearest_lower_preimage(black_box(p)).unwrap());
            }
        });
        let upper = measure(ops, || {
            for p in probes {
                black_box(store.nearest_upper_preimage(black_box(p)).unwrap());
            }
        });
        let exact = measure(ops, || {
            for p in probes {
                black_box(store.exact_preimage(black_box(p)).unwrap());
            }
        });
        let empty = measure(ops, || {
            for _ in 0..probes.len() {
                black_box(store.is_empty().unwrap());
            }
        });

        table.insert(("nearest_lower_preimage", data.size, name), lower);
        table.insert(("nearest_upper_preimage", data.size, name), upper);
        table.insert(("exact_preimage", data.size, name), exact);
        table.insert(("is_empty", data.size, name), empty);
        eprintln!(
            "[provider] {name}: {} entries done",
            group_digits(data.size)
        );
    }
    eprintln!("[provider] {name}: finished in {:.1?}\n", start.elapsed());
}

/// Times every write method for one implementation across all dataset sizes.
fn bench_writer<W>(name: &'static str, datasets: &[Dataset], table: &mut Table)
where
    W: Default + PreimagesWriterMut,
    W::Error: Debug,
{
    let start = Instant::now();
    eprintln!("[writer] {name}: starting");
    for data in datasets {
        let entries = &data.entries;

        let bulk = measure(1, || {
            let mut store = W::default();
            store.write_preimages_mut(entries.as_slice()).unwrap();
            black_box(&store);
        });
        let single = measure(1, || {
            let mut store = W::default();
            for entry in entries {
                store.write_preimage_entry_mut(entry).unwrap();
            }
            black_box(&store);
        });

        table.insert(("write_preimages", data.size, name), bulk);
        table.insert(("write_preimage_entry", data.size, name), single);
        eprintln!("[writer] {name}: {} entries done", group_digits(data.size));
    }
    eprintln!("[writer] {name}: finished in {:.1?}\n", start.elapsed());
}

/// A dataset and a fixed probe set, built once and shared across all implementations.
struct Dataset {
    size: usize,
    entries: Vec<PreimageEntry>,
    probes: Vec<Image>,
}

impl Dataset {
    fn new(size: usize) -> Self {
        let mut rng = SplitMix64::new(0x9e37_79b9_7f4a_7c15);
        let entries: Vec<PreimageEntry> = (0..size)
            .map(|_| PreimageEntry::new(Bytes::copy_from_slice(&rng.next().to_be_bytes())))
            .collect();

        // Alternate present images (hits) with fresh random images (almost-surely misses).
        let mut probe_rng = SplitMix64::new(0x1234_5678_9abc_def0);
        let probes = (0..PROBE_COUNT)
            .map(|i| {
                if i % 2 == 0 && !entries.is_empty() {
                    entries[probe_rng.next() as usize % entries.len()].image()
                } else {
                    keccak256(probe_rng.next().to_be_bytes())
                }
            })
            .collect();

        Self {
            size,
            entries,
            probes,
        }
    }
}

/// Runs `batch` `WARMUP` times untimed, then `ROUNDS` times timed, returning the fastest round
/// divided by `ops` (the number of operations one batch performs).
fn measure(ops: u64, mut batch: impl FnMut()) -> Duration {
    for _ in 0..WARMUP {
        batch();
    }
    let mut best = Duration::MAX;
    for _ in 0..ROUNDS {
        let start = Instant::now();
        batch();
        best = best.min(start.elapsed());
    }
    best / ops.max(1) as u32
}

/// Deterministic SplitMix64 PRNG — avoids a dev-dependency for reproducible data.
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// Prints one method's matrix: rows are sizes, columns are implementations.
fn render(method: &str, table: &Table) {
    let size_w = SIZES
        .iter()
        .map(|n| group_digits(*n).len())
        .max()
        .unwrap_or(0)
        .max("entries".len());

    let cells: Vec<Vec<String>> = SIZES
        .iter()
        .map(|&size| {
            IMPLS
                .iter()
                .map(|&name| {
                    table
                        .get(&(method, size, name))
                        .map_or_else(|| "-".to_string(), |d| fmt_dur(*d))
                })
                .collect()
        })
        .collect();

    let col_w: Vec<usize> = IMPLS
        .iter()
        .enumerate()
        .map(|(c, name)| {
            cells
                .iter()
                .map(|row| row[c].len())
                .max()
                .unwrap_or(0)
                .max(name.len())
        })
        .collect();

    println!("{method}");
    print!("  {:>size_w$}", "entries");
    for (name, w) in IMPLS.iter().zip(&col_w) {
        print!("  {name:>w$}");
    }
    println!();

    let total = size_w + col_w.iter().map(|w| w + 2).sum::<usize>();
    println!("  {}", "-".repeat(total));

    for (&size, row) in SIZES.iter().zip(&cells) {
        print!("  {:>size_w$}", group_digits(size));
        for (cell, w) in row.iter().zip(&col_w) {
            print!("  {cell:>w$}");
        }
        println!();
    }
    println!();
}

/// Formats a duration with an adaptive unit and two significant decimals.
fn fmt_dur(d: Duration) -> String {
    let ns = d.as_nanos() as f64;
    if ns < 1_000.0 {
        format!("{ns:.0} ns")
    } else if ns < 1_000_000.0 {
        format!("{:.2} us", ns / 1_000.0)
    } else if ns < 1_000_000_000.0 {
        format!("{:.2} ms", ns / 1_000_000.0)
    } else {
        format!("{:.2} s", ns / 1_000_000_000.0)
    }
}

/// Renders an integer with `_` thousands separators (e.g. `1_048_576`).
fn group_digits(mut n: usize) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut groups = Vec::new();
    while n > 0 {
        groups.push(n % 1000);
        n /= 1000;
    }
    let mut out = groups.pop().unwrap().to_string();
    for g in groups.into_iter().rev() {
        out.push('_');
        out.push_str(&format!("{g:03}"));
    }
    out
}
