//! Checks that the facade exposes everything a downstream crate needs without it having to depend
//! on `alloy-preimages-core` directly — in particular the `forward_*` macros, whose expansion
//! names the defining crate.

use core::convert::Infallible;

use alloy_preimages::{
    Image, PreimageEntry, PreimageEntryRef, PreimagesProvider, PreimagesProviderMut,
    PreimagesWriter, PreimagesWriterMut, forward_preimages_provider_mut,
    forward_preimages_writer_mut, stores::InMemoryPreimages,
};
use alloy_primitives::Bytes;

#[derive(Default)]
struct Downstream(InMemoryPreimages);

impl PreimagesProvider for Downstream {
    type Error = Infallible;

    fn nearest_lower_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        self.0.nearest_lower_preimage(image)
    }

    fn nearest_upper_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        self.0.nearest_upper_preimage(image)
    }
}

forward_preimages_provider_mut!(Downstream);

struct DownstreamWriter;

impl PreimagesWriter for DownstreamWriter {
    type Error = Infallible;

    fn write_preimages<'a>(
        &self,
        _: impl IntoIterator<Item = impl Into<PreimageEntryRef<'a>>>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }
}

forward_preimages_writer_mut!(DownstreamWriter);

#[test]
fn macros_expand_through_the_facade() {
    let mut store = Downstream::default();
    store.0.insert(Bytes::from_static(b"hello"));
    let image = alloy_primitives::keccak256(b"hello");

    assert_eq!(
        store.exact_preimage_mut(&image).unwrap(),
        Some(Bytes::from_static(b"hello"))
    );
    assert!(!store.is_empty_mut().unwrap());

    DownstreamWriter
        .write_preimage_entry_mut(&PreimageEntry::empty())
        .unwrap();
}
