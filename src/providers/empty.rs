use std::convert::Infallible;

use crate::{Image, Preimage, PreimageEntry, PreimagesProvider, PreimagesProviderMut};

/// A zero-sized [`PreimagesProvider`] that never returns any entry.
///
/// Useful as a placeholder or as the base of a recorder when no fallback lookup is desired.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(::serde::Serialize, ::serde::Deserialize))]
pub struct EmptyPreimages;

impl EmptyPreimages {
    /// Creates a new empty provider.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl PreimagesProvider for EmptyPreimages {
    type Error = Infallible;

    #[inline]
    fn nearest_lower_preimage(&self, _: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn nearest_upper_preimage(&self, _: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn exact_preimage(&self, _: &Image) -> Result<Option<Preimage>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn is_empty(&self) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

impl PreimagesProviderMut for EmptyPreimages {
    type Error = Infallible;

    #[inline]
    fn nearest_lower_preimage_mut(
        &mut self,
        _: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn nearest_upper_preimage_mut(
        &mut self,
        _: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn exact_preimage_mut(&mut self, _: &Image) -> Result<Option<Preimage>, Self::Error> {
        Ok(None)
    }

    #[inline]
    fn is_empty_mut(&mut self) -> Result<bool, Self::Error> {
        Ok(true)
    }
}
