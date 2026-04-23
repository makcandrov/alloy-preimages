use std::{
    collections::{BTreeMap, btree_map},
    convert::Infallible,
};

use alloy_primitives::keccak256;
use quick_impl::quick_impl;

use crate::{
    Image, Preimage, PreimageEntry, PreimageEntryRef, PreimagesProvider, PreimagesProviderMut,
    PreimagesWriterMut,
};

/// An in-memory store of keccak256 preimages, backed by a sorted [`BTreeMap`].
///
/// Entries are keyed by their [`Image`] (keccak256 hash), giving O(log n) lookups and
/// deterministic iteration order. This is the default [`PreimagesProvider`] implementation and
/// is suitable for tests, caches, and recording the output of lazier providers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(::serde::Serialize, ::serde::Deserialize))]
#[quick_impl(impl From, impl Into)]
pub struct InMemoryPreimages {
    #[cfg_attr(feature = "serde", serde(flatten))]
    preimages: BTreeMap<Image, Preimage>,
}

impl InMemoryPreimages {
    /// Creates an empty store.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            preimages: BTreeMap::new(),
        }
    }

    /// Returns the number of entries.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.preimages.len()
    }

    /// Returns `true` if the store holds no entries.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.preimages.is_empty()
    }

    /// Hashes `preimage` with keccak256, inserts the resulting entry, and returns its [`Image`].
    ///
    /// If an entry for the computed image already exists it is left unchanged (preimages are
    /// immutable by construction: the same image always maps to the same preimage).
    #[inline]
    pub fn insert(&mut self, preimage: Preimage) -> Image {
        let image = keccak256(&preimage);
        self.insert_unchecked(image, preimage);
        image
    }

    /// Inserts an already-constructed [`PreimageEntry`], returning `true` if it was new.
    #[inline]
    pub fn insert_entry(&mut self, entry: PreimageEntry) -> bool {
        let (image, preimage) = entry.into_parts();
        self.insert_unchecked(image, preimage)
    }

    /// Inserts a borrowed [`PreimageEntryRef`], cloning the preimage only when the entry is new.
    #[inline]
    pub fn insert_entry_ref(&mut self, entry: PreimageEntryRef<'_>) -> bool {
        let (image, preimage) = entry.as_parts();
        self.insert_unchecked_with(*image, || preimage.clone())
    }

    /// Inserts `(image, preimage)` without verifying `image == keccak256(preimage)`.
    ///
    /// Returns `true` if the entry was new. Prefer [`insert`](Self::insert) or
    /// [`insert_entry`](Self::insert_entry) when the invariant has not already been established —
    /// see the crate-level security note.
    #[inline]
    pub fn insert_unchecked(&mut self, image: Image, preimage: Preimage) -> bool {
        self.insert_unchecked_with(image, || preimage)
    }

    /// Like [`insert_unchecked`](Self::insert_unchecked), but defers constructing the preimage
    /// until it is known to be needed.
    ///
    /// The `preimage` closure is called at most once: only when no entry for `image` exists. In
    /// debug builds, when an entry already exists, the closure is still called and its output is
    /// checked against the stored preimage via [`debug_assert_eq!`].
    #[inline]
    pub fn insert_unchecked_with(
        &mut self,
        image: Image,
        preimage: impl FnOnce() -> Preimage,
    ) -> bool {
        match self.preimages.entry(image) {
            btree_map::Entry::Occupied(e) => {
                debug_assert_eq!(e.get(), &preimage());
                false
            }
            btree_map::Entry::Vacant(e) => {
                e.insert(preimage());
                true
            }
        }
    }

    /// Builds a store from `(image, preimage)` pairs without verifying their keccak256 invariants.
    ///
    /// See the crate-level security note: only use this when the pairs come from a trusted
    /// source.
    #[must_use]
    pub fn from_iter_unchecked(iter: impl IntoIterator<Item = (Image, Preimage)>) -> Self {
        iter.into_iter()
            .map(|(image, preimage)| PreimageEntry::new_unchecked(image, preimage))
            .collect()
    }

    /// Returns an iterator of [`PreimageEntryRef`]s over all entries, in ascending image order.
    pub fn iter(&self) -> impl Iterator<Item = PreimageEntryRef<'_>> {
        self.into_iter()
    }
}

impl FromIterator<PreimageEntry> for InMemoryPreimages {
    fn from_iter<T: IntoIterator<Item = PreimageEntry>>(iter: T) -> Self {
        Self {
            preimages: iter.into_iter().map(PreimageEntry::into_parts).collect(),
        }
    }
}

impl<'a> FromIterator<&'a PreimageEntry> for InMemoryPreimages {
    fn from_iter<T: IntoIterator<Item = &'a PreimageEntry>>(iter: T) -> Self {
        iter.into_iter().cloned().collect()
    }
}

impl IntoIterator for InMemoryPreimages {
    type Item = PreimageEntry;

    type IntoIter = std::iter::Map<
        btree_map::IntoIter<Image, Preimage>,
        fn((Image, Preimage)) -> PreimageEntry,
    >;

    fn into_iter(self) -> Self::IntoIter {
        #[inline(always)]
        fn map((image, preimage): (Image, Preimage)) -> PreimageEntry {
            PreimageEntry::new_unchecked(image, preimage)
        }
        self.preimages.into_iter().map(map)
    }
}

impl<'a> IntoIterator for &'a InMemoryPreimages {
    type Item = PreimageEntryRef<'a>;

    type IntoIter = std::iter::Map<
        btree_map::Iter<'a, Image, Preimage>,
        for<'b> fn((&'b Image, &'b Preimage)) -> PreimageEntryRef<'b>,
    >;

    fn into_iter(self) -> Self::IntoIter {
        #[inline(always)]
        fn map<'b>((image, preimage): (&'b Image, &'b Preimage)) -> PreimageEntryRef<'b> {
            PreimageEntryRef::new_unchecked(image, preimage)
        }
        self.preimages.iter().map(map)
    }
}

impl PreimagesProvider for InMemoryPreimages {
    type Error = Infallible;

    #[inline]
    fn nearest_lower_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(self
            .preimages
            .range(..=*image)
            .next_back()
            .map(|(image, preimage)| PreimageEntry::new_unchecked(*image, preimage.clone())))
    }

    #[inline]
    fn nearest_upper_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(self
            .preimages
            .range(*image..)
            .next()
            .map(|(image, preimage)| PreimageEntry::new_unchecked(*image, preimage.clone())))
    }

    #[inline]
    fn exact_preimage(&self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        Ok(self.preimages.get(image).cloned())
    }

    #[inline]
    fn is_empty(&self) -> Result<bool, Self::Error> {
        Ok(self.preimages.is_empty())
    }
}

impl PreimagesProviderMut for InMemoryPreimages {
    type Error = Infallible;

    #[inline]
    fn nearest_lower_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        self.nearest_lower_preimage(image)
    }

    #[inline]
    fn nearest_upper_preimage_mut(
        &mut self,
        image: &Image,
    ) -> Result<Option<PreimageEntry>, Self::Error> {
        self.nearest_upper_preimage(image)
    }

    #[inline]
    fn exact_preimage_mut(&mut self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        self.exact_preimage(image)
    }

    #[inline]
    fn is_empty_mut(&mut self) -> Result<bool, Self::Error> {
        self.is_empty()
    }
}

impl PreimagesWriterMut for InMemoryPreimages {
    type Error = Infallible;

    #[inline]
    fn write_preimages_mut<'a>(
        &mut self,
        preimages: impl IntoIterator<Item = impl Into<PreimageEntryRef<'a>>>,
    ) -> Result<(), Self::Error> {
        for entry in preimages.into_iter() {
            self.insert_entry_ref(entry.into());
        }
        Ok(())
    }

    #[inline]
    fn write_preimage_entry_mut<'a>(
        &mut self,
        entry: impl Into<PreimageEntryRef<'a>>,
    ) -> Result<(), Self::Error> {
        self.insert_entry_ref(entry.into());
        Ok(())
    }
}
