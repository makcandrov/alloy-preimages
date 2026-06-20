use std::error::Error;

use quick_impl::quick_impl;

use crate::{Image, Preimage, PreimageEntry};

/// A boxed, type-erased [`PreimagesProvider`].
pub type BoxedPreimagesProvider<Error> = Box<dyn PreimagesProvider<Error = Error>>;

/// A boxed, type-erased [`PreimagesProviderMut`].
pub type BoxedPreimagesProviderMut<Error> = Box<dyn PreimagesProviderMut<Error = Error>>;

/// Read-only provider for looking up keccak256 preimages.
///
/// Implementors store a sorted set of preimage entries and support nearest-neighbor lookups by
/// image value. The [`nearest_lower_preimage`](Self::nearest_lower_preimage) and
/// [`nearest_upper_preimage`](Self::nearest_upper_preimage) methods are the fundamental
/// operations; the others have default implementations built on top of them and may be overridden
/// for performance.
#[auto_impl::auto_impl(&, &mut, Box, Rc, Arc)]
pub trait PreimagesProvider {
    /// The error type returned by provider operations.
    type Error: Error;

    /// Returns the entry with the largest image less than or equal to `image`, or `None` if no
    /// such entry exists.
    fn nearest_lower_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error>;

    /// Returns the entry with the smallest image greater than or equal to `image`, or `None` if
    /// no such entry exists.
    fn nearest_upper_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error>;

    /// Returns the preimage for an exact `image` match, or `None` if the image is not present.
    ///
    /// The default implementation delegates to [`nearest_lower_preimage`](Self::nearest_lower_preimage)
    /// and checks for an exact match.
    #[inline]
    fn exact_preimage(&self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        if let Some(entry) = self.nearest_lower_preimage(image)? {
            Ok((entry.image_ref() == image).then_some(entry.into_preimage()))
        } else {
            Ok(None)
        }
    }

    /// Returns `true` if the provider contains no preimage entries.
    ///
    /// The default implementation delegates to
    /// [`nearest_upper_preimage`](Self::nearest_upper_preimage) starting from `Image::ZERO`.
    #[inline]
    fn is_empty(&self) -> Result<bool, Self::Error> {
        Ok(self.nearest_upper_preimage(&Image::ZERO)?.is_none())
    }
}

/// Mutable provider for looking up keccak256 preimages.
///
/// Like [`PreimagesProvider`], but takes `&mut self`, allowing implementations to update internal
/// state (e.g. caches) on each lookup.
#[auto_impl::auto_impl(&mut, Box)]
pub trait PreimagesProviderMut {
    /// The error type returned by provider operations.
    type Error: Error;

    /// Returns the entry with the largest image less than or equal to `image`, or `None` if no
    /// such entry exists.
    fn nearest_lower_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error>;

    /// Returns the entry with the smallest image greater than or equal to `image`, or `None` if
    /// no such entry exists.
    fn nearest_upper_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error>;

    /// Returns the preimage for an exact `image` match, or `None` if the image is not present.
    ///
    /// The default implementation delegates to
    /// [`nearest_lower_preimage_mut`](Self::nearest_lower_preimage_mut) and checks for an exact
    /// match.
    #[inline]
    fn exact_preimage_mut(&mut self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        if let Some(preimage) = self.nearest_lower_preimage_mut(image)? {
            Ok((preimage.image_ref() == image).then_some(preimage.into_preimage()))
        } else {
            Ok(None)
        }
    }

    /// Returns `true` if the provider contains no preimage entries.
    ///
    /// The default implementation delegates to
    /// [`nearest_upper_preimage_mut`](Self::nearest_upper_preimage_mut) starting from
    /// `Image::ZERO`.
    #[inline]
    fn is_empty_mut(&mut self) -> Result<bool, Self::Error> {
        Ok(self.nearest_upper_preimage_mut(&Image::ZERO)?.is_none())
    }
}

/// Wraps a [`PreimagesProvider`] to implement [`PreimagesProviderMut`].
///
/// This is useful when you have a read-only provider but need to pass it to an API that requires
/// [`PreimagesProviderMut`]. The `_mut` trait methods forward directly to the shared counterpart,
/// so wrapping adds no runtime overhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[quick_impl(impl From)]
pub struct WrapPreimagesProvider<P>(#[quick_impl(impl Deref, impl DerefMut)] pub P);

impl<P> WrapPreimagesProvider<P> {
    /// Creates a new wrapper around the given provider.
    #[inline]
    #[must_use]
    pub const fn new(provider: P) -> Self {
        Self(provider)
    }
}

impl<P: PreimagesProvider> PreimagesProviderMut for WrapPreimagesProvider<P> {
    type Error = P::Error;

    #[inline]
    fn nearest_lower_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        self.0.nearest_lower_preimage(image)
    }

    #[inline]
    fn nearest_upper_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        self.0.nearest_upper_preimage(image)
    }

    #[inline]
    fn exact_preimage_mut(&mut self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        self.0.exact_preimage(image)
    }

    #[inline]
    fn is_empty_mut(&mut self) -> Result<bool, Self::Error> {
        self.0.is_empty()
    }
}

/// Implements [`PreimagesProviderMut`] for a type that already implements
/// [`PreimagesProvider`], forwarding each `_mut` method to its shared-reference counterpart.
///
/// Use this when you want a read-only provider to satisfy a [`PreimagesProviderMut`] bound
/// directly, instead of wrapping it in [`WrapPreimagesProvider`]. The forwarding adds no runtime
/// overhead.
///
/// ```ignore
/// // Plain type or path.
/// forward_preimages_provider_mut!(MyProvider);
/// forward_preimages_provider_mut!(my_mod::MyProvider);
///
/// // Generic parameters (lifetimes, types, const generics) in square brackets,
/// // with an optional `where` clause.
/// forward_preimages_provider_mut!([T] MyProvider<T> where T: PreimagesProvider);
/// forward_preimages_provider_mut!(['a, T, const N: usize] MyProvider<'a, T, N> where T: Clone);
/// ```
#[macro_export]
macro_rules! forward_preimages_provider_mut {
    // No generic parameters.
    ($t:ty $(where $($where:tt)*)?) => {
        $crate::forward_preimages_provider_mut!(@imp [] $t [$($($where)*)?]);
    };
    // Generic parameters in leading square brackets.
    ([$($generics:tt)*] $t:ty $(where $($where:tt)*)?) => {
        $crate::forward_preimages_provider_mut!(@imp [$($generics)*] $t [$($($where)*)?]);
    };
    // Internal: emit the impl.
    (@imp [$($generics:tt)*] $t:ty [$($where:tt)*]) => {
        impl<$($generics)*> $crate::PreimagesProviderMut for $t
        where
            $($where)*
        {
            type Error = <Self as $crate::PreimagesProvider>::Error;

            #[inline]
            fn nearest_lower_preimage_mut(
                &mut self,
                image: &$crate::Image,
            ) -> ::core::result::Result<::core::option::Option<$crate::PreimageEntry>, Self::Error>
            {
                $crate::PreimagesProvider::nearest_lower_preimage(self, image)
            }

            #[inline]
            fn nearest_upper_preimage_mut(
                &mut self,
                image: &$crate::Image,
            ) -> ::core::result::Result<::core::option::Option<$crate::PreimageEntry>, Self::Error>
            {
                $crate::PreimagesProvider::nearest_upper_preimage(self, image)
            }

            #[inline]
            fn exact_preimage_mut(
                &mut self,
                image: &$crate::Image,
            ) -> ::core::result::Result<::core::option::Option<$crate::Preimage>, Self::Error> {
                $crate::PreimagesProvider::exact_preimage(self, image)
            }

            #[inline]
            fn is_empty_mut(&mut self) -> ::core::result::Result<bool, Self::Error> {
                $crate::PreimagesProvider::is_empty(self)
            }
        }
    };
}
