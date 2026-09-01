use quick_impl::quick_impl;

use crate::{
    Image, PreimageEntry, PreimageEntryRef, PreimagesProvider, PreimagesProviderMut,
    PreimagesWriter, PreimagesWriterMut, WrapPreimagesProvider,
};

/// Strategy for intercepting [`PreimagesProviderMut`] lookups on behalf of a
/// [`CachedProvider`].
///
/// Implementors choose how — and whether — to answer from their own state before falling through
/// to the underlying provider. A trivial cache forwards every call unchanged; a real cache
/// consults its own storage first and only invokes the provider on a miss, then typically records
/// the result.
pub trait PreimagesCache<P: PreimagesProviderMut>: Sized {
    /// Services a [`PreimagesProviderMut::nearest_lower_preimage_mut`] call.
    fn nearest_lower_preimage_mut(
        &mut self,
        provider: &mut P,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, P::Error>;

    /// Services a [`PreimagesProviderMut::nearest_upper_preimage_mut`] call.
    fn nearest_upper_preimage_mut(
        &mut self,
        provider: &mut P,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, P::Error>;
}

/// A [`PreimagesCache`] that can be constructed from the provider it will wrap.
///
/// The cache receives a mutable reference to the provider during initialization so it can, for
/// example, prefetch or warm itself from the underlying source.
pub trait PreimagesCacheInit<P: PreimagesProviderMut>: PreimagesCache<P> {
    /// Parameters supplied to [`new_init`](Self::new_init).
    type Params;

    /// Error type returned when initialization fails.
    type InitError;

    /// Builds a cache, given mutable access to the provider and caller-supplied `params`.
    fn new_init(provider: &mut P, params: Self::Params) -> Result<Self, Self::InitError>;
}

/// Pairs a [`PreimagesProviderMut`] with a [`PreimagesCache`] so lookups can be served from the
/// cache before falling back to the provider.
///
/// Forwards [`PreimagesProviderMut`] calls to the cache, and any
/// [`PreimagesWriter`]/[`PreimagesWriterMut`] calls to the cache when it also implements the
/// writer traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(::serde::Serialize, ::serde::Deserialize))]
#[quick_impl(pub into_parts)]
#[quick_impl_all(pub const get = "{}", pub const get_mut = "{}_mut", pub into, pub take, pub replace)]
pub struct CachedProvider<P, C> {
    provider: P,
    cache: C,
}

impl<P, C> CachedProvider<WrapPreimagesProvider<P>, C>
where
    P: PreimagesProvider,
    C: PreimagesCache<WrapPreimagesProvider<P>>,
{
    /// Assembles a cached provider from a read-only [`PreimagesProvider`] and an existing cache,
    /// without running cache initialization.
    #[inline]
    #[must_use]
    pub const fn from_raw(provider: P, cache: C) -> Self {
        Self::from_raw_mut(WrapPreimagesProvider(provider), cache)
    }
}

impl<P, C> CachedProvider<WrapPreimagesProvider<P>, C>
where
    P: PreimagesProvider,
    C: PreimagesCacheInit<WrapPreimagesProvider<P>>,
{
    /// Wraps a read-only [`PreimagesProvider`] and constructs the cache via
    /// [`PreimagesCacheInit::new_init`].
    #[inline]
    pub fn new(provider: P, params: C::Params) -> Result<Self, C::InitError> {
        Self::new_mut(WrapPreimagesProvider(provider), params)
    }
}

impl<P, C> CachedProvider<P, C>
where
    P: PreimagesProviderMut,
    C: PreimagesCache<P>,
{
    /// Assembles a cached provider from a [`PreimagesProviderMut`] and an existing cache, without
    /// running cache initialization.
    #[inline]
    #[must_use]
    pub const fn from_raw_mut(provider: P, cache: C) -> Self {
        Self { provider, cache }
    }
}

impl<P, C> CachedProvider<P, C>
where
    P: PreimagesProviderMut,
    C: PreimagesCacheInit<P>,
{
    /// Wraps a [`PreimagesProviderMut`] and constructs the cache via
    /// [`PreimagesCacheInit::new_init`].
    #[inline]
    pub fn new_mut(mut provider: P, params: C::Params) -> Result<Self, C::InitError> {
        let cache = C::new_init(&mut provider, params)?;
        Ok(Self::from_raw_mut(provider, cache))
    }
}

impl<P, C> PreimagesProviderMut for CachedProvider<P, C>
where
    P: PreimagesProviderMut,
    C: PreimagesCache<P>,
{
    type Error = P::Error;

    fn nearest_lower_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        PreimagesCache::nearest_lower_preimage_mut(&mut self.cache, &mut self.provider, image)
    }

    fn nearest_upper_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        PreimagesCache::nearest_upper_preimage_mut(&mut self.cache, &mut self.provider, image)
    }
}

impl<P, C> PreimagesWriter for CachedProvider<P, C>
where
    C: PreimagesWriter,
{
    type Error = C::Error;

    #[inline]
    fn write_preimages<'a>(
        &self,
        preimages: impl IntoIterator<Item = impl Into<PreimageEntryRef<'a>>>,
    ) -> Result<(), Self::Error> {
        self.cache.write_preimages(preimages)
    }

    #[inline]
    fn write_preimage_entry<'a>(
        &self,
        preimage: impl Into<PreimageEntryRef<'a>>,
    ) -> Result<(), Self::Error> {
        self.cache.write_preimage_entry(preimage)
    }
}

impl<P, C> PreimagesWriterMut for CachedProvider<P, C>
where
    C: PreimagesWriterMut,
{
    type Error = C::Error;

    #[inline]
    fn write_preimage_entry_mut<'a>(
        &mut self,
        preimage: impl Into<PreimageEntryRef<'a>>,
    ) -> Result<(), Self::Error> {
        self.cache.write_preimage_entry_mut(preimage)
    }

    #[inline]
    fn write_preimages_mut<'a>(
        &mut self,
        preimages: impl IntoIterator<Item = impl Into<PreimageEntryRef<'a>>>,
    ) -> Result<(), Self::Error> {
        self.cache.write_preimages_mut(preimages)
    }
}
