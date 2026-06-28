# alloy-preimages

Traits and types for working with keccak256 preimages.

## Example

```rust
use alloy_preimages::{Preimage, PreimagesProviderMut, providers::InMemoryPreimages};

let mut db = InMemoryPreimages::new();
let image = db.insert(Preimage::from_static(b"hello"));

assert_eq!(db.exact_preimage_mut(&image).unwrap().unwrap().as_ref(), b"hello");
```

## Features

- `serde` — `Serialize`/`Deserialize` impls for the owned types.

## License

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT) at your option.
