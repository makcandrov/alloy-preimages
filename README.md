# alloy-preimages

Traits and types for working with keccak256 preimages.

## Example

```rust
use alloy_preimages::{Preimage, PreimagesProviderMut, stores::InMemoryPreimages};

let mut db = InMemoryPreimages::new();
let image = db.insert(Preimage::from_static(b"hello"));

assert_eq!(db.exact_preimage_mut(&image).unwrap().unwrap().as_ref(), b"hello");
```

## Features

Both crates are `no_std` with `alloc`; disable default features to build without `std`.

`alloy-preimages-core`:

- `std` *(default)* — enables `std` on `alloy-primitives`.
- `serde` — `Serialize`/`Deserialize` impls for the owned types.

`alloy-preimages`:

- `std` *(default)*
- `serde`

## Benchmarks

| use case | store | why |
| --- | --- | --- |
| Build once, then read | `ImmutablePreimages` | Lookups are flat at ~10–20 ns from one entry to four million. Read-only: build it with `InMemoryPreimages::freeze()` or by collecting entries. |
| Read/write, up to ~10k entries | `InMemoryPreimages` | Simplest, and the fastest writer at every size. Lookups are `O(log n)` — ~20 ns at 10 entries, ~75 ns at 10k. |
| Read/write, past ~100k entries | `TieredPreimages` | Folds its write buffer into a frozen snapshot, so lookups stay near-flat where `InMemoryPreimages` degrades: ~65 ns vs ~190 ns at four million entries. |

`TieredPreimages` trades write throughput for that: it matches `InMemoryPreimages` up to ~100k
entries, then loses ground to the repeated merges (~1.5x slower at one million, ~4x at four
million). Below ~10k entries its two-tier lookup is also slightly slower than a plain
`InMemoryPreimages`, so it only pays off once the store is large.

Reproduce with:

```sh
cargo bench --bench providers
```

Figures above come from a single machine and are only meaningful relative to each other.

## License

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option.
