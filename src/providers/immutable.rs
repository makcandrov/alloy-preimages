use std::{convert::Infallible, ops::Range};

use crate::{
    Image, Preimage, PreimageEntry, PreimageEntryRef, PreimagesProvider, PreimagesProviderMut,
    providers::InMemoryPreimages,
};

/// An immutable, read-only in-memory store of keccak256 preimages, backed by a sorted slice and a
/// cached prefix index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImmutableInMemoryPreimages {
    /// Entries sorted ascending by [`Image`], with no two entries sharing an image.
    entries: Box<[PreimageEntry]>,

    /// Prefix jump table of length `2^prefix_bits + 1`. Entries whose image has top-bits prefix `k`
    /// occupy `entries[index[k]..index[k + 1]]`. Fully derived from [`entries`](Self::entries).
    index: Box<[u32]>,

    /// Number of leading image bits used as the prefix key into [`index`](Self::index). Chosen so
    /// the table holds roughly one entry per bucket; always in `0..=32`.
    prefix_bits: u32,
}

/// Maximum prefix width, bounded by the 32 bits read from the image's first four bytes.
const MAX_PREFIX_BITS: u32 = 32;

impl ImmutableInMemoryPreimages {
    /// Creates an empty store.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of leading image bits used as the prefix key into the jump table.
    #[inline]
    #[must_use]
    pub fn prefix_bits(&self) -> u32 {
        self.prefix_bits
    }

    /// Returns the number of entries.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the store holds no entries.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the entries as a sorted slice, in ascending image order.
    #[inline]
    #[must_use]
    pub fn as_slice(&self) -> &[PreimageEntry] {
        &self.entries
    }

    /// Builds a store from `(image, preimage)` pairs without verifying their keccak256 invariants.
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

    /// Sorts and deduplicates `entries` (keeping one entry per image), producing a valid store.
    fn from_unsorted(mut entries: Vec<PreimageEntry>) -> Self {
        entries.sort_unstable();
        // Equal images imply equal preimages (the keccak256 invariant), so it is safe to keep an
        // arbitrary representative for each image.
        entries.dedup_by(|a, b| a.image_ref() == b.image_ref());
        Self::from_sorted_unchecked(entries.into_boxed_slice())
    }

    /// Builds a store (and its prefix index) from entries already sorted ascending by image and
    /// free of image duplicates.
    fn from_sorted_unchecked(entries: Box<[PreimageEntry]>) -> Self {
        debug_assert!(
            entries
                .windows(2)
                .all(|w| w[0].image_ref() < w[1].image_ref()),
            "entries must be strictly ascending by image",
        );
        debug_assert!(
            entries.len() <= u32::MAX as usize,
            "store holds more entries than the prefix index can address",
        );
        let prefix_bits = (entries.len() as u64).max(1).ilog2().min(MAX_PREFIX_BITS);
        let index = build_index(&entries, prefix_bits);
        Self {
            entries,
            index,
            prefix_bits,
        }
    }

    /// Returns the half-open range of entries whose image shares the given prefix `bucket`.
    #[inline]
    fn bucket_range(&self, bucket: usize) -> Range<usize> {
        self.index[bucket] as usize..self.index[bucket + 1] as usize
    }

    /// Returns the entry with the largest image less than or equal to `image`.
    #[inline]
    fn nearest_lower(&self, image: &Image) -> Option<&PreimageEntry> {
        let range = self.bucket_range(prefix_of(image, self.prefix_bits));
        let start = range.start;
        // Every entry before `start` has a smaller prefix, hence a smaller image. Within the
        // bucket, count those still `<= image`; the last of all such entries is the nearest lower.
        let count = self.entries[range].partition_point(|e| e.image_ref() <= image);
        (start + count).checked_sub(1).map(|i| &self.entries[i])
    }

    /// Returns the entry with the smallest image greater than or equal to `image`.
    #[inline]
    fn nearest_upper(&self, image: &Image) -> Option<&PreimageEntry> {
        let range = self.bucket_range(prefix_of(image, self.prefix_bits));
        let start = range.start;
        // Entries before `start` are all `< image`; within the bucket, skip those still `< image`.
        // The entry at the resulting index (the first bucket of a higher prefix, if the bucket is
        // exhausted) is the nearest upper.
        let count = self.entries[range].partition_point(|e| e.image_ref() < image);
        self.entries.get(start + count)
    }

    /// Returns a reference to the entry for an exact `image` match.
    #[inline]
    fn exact(&self, image: &Image) -> Option<&PreimageEntry> {
        let range = self.bucket_range(prefix_of(image, self.prefix_bits));
        let start = range.start;
        self.entries[range]
            .binary_search_by(|e| e.image_ref().cmp(image))
            .ok()
            .map(|i| &self.entries[start + i])
    }
}

/// Extracts the top `prefix_bits` bits of `image` (big-endian), used as the jump-table key.
#[inline]
fn prefix_of(image: &Image, prefix_bits: u32) -> usize {
    if prefix_bits == 0 {
        return 0;
    }
    let top = u32::from_be_bytes([image.0[0], image.0[1], image.0[2], image.0[3]]);
    (top >> (MAX_PREFIX_BITS - prefix_bits)) as usize
}

/// Builds the prefix jump table: `index[k]` is the position of the first entry whose prefix is
/// `>= k`, so `entries[index[k]..index[k + 1]]` is the run sharing prefix `k`.
fn build_index(entries: &[PreimageEntry], prefix_bits: u32) -> Box<[u32]> {
    let num_buckets = 1usize << prefix_bits;
    let mut index = Vec::with_capacity(num_buckets + 1);
    // Entries are sorted, so their prefixes are non-decreasing: a single forward scan fills the
    // table in O(num_buckets + len).
    let mut i = 0usize;
    for k in 0..=num_buckets {
        while i < entries.len() && prefix_of(entries[i].image_ref(), prefix_bits) < k {
            i += 1;
        }
        index.push(i as u32);
    }
    index.into_boxed_slice()
}

impl Default for ImmutableInMemoryPreimages {
    #[inline]
    fn default() -> Self {
        Self::from_sorted_unchecked(Box::default())
    }
}

impl FromIterator<PreimageEntry> for ImmutableInMemoryPreimages {
    fn from_iter<T: IntoIterator<Item = PreimageEntry>>(iter: T) -> Self {
        Self::from_unsorted(iter.into_iter().collect())
    }
}

impl<'a> FromIterator<&'a PreimageEntry> for ImmutableInMemoryPreimages {
    fn from_iter<T: IntoIterator<Item = &'a PreimageEntry>>(iter: T) -> Self {
        iter.into_iter().cloned().collect()
    }
}

impl From<InMemoryPreimages> for ImmutableInMemoryPreimages {
    /// Converts a mutable store into an immutable one, reusing its ascending order (no re-sort).
    #[inline]
    fn from(preimages: InMemoryPreimages) -> Self {
        Self::from_sorted_unchecked(preimages.into_iter().collect())
    }
}

impl IntoIterator for ImmutableInMemoryPreimages {
    type Item = PreimageEntry;

    type IntoIter = std::vec::IntoIter<PreimageEntry>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_vec().into_iter()
    }
}

impl<'a> IntoIterator for &'a ImmutableInMemoryPreimages {
    type Item = PreimageEntryRef<'a>;

    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, PreimageEntry>,
        for<'b> fn(&'b PreimageEntry) -> PreimageEntryRef<'b>,
    >;

    fn into_iter(self) -> Self::IntoIter {
        #[inline(always)]
        fn map(entry: &PreimageEntry) -> PreimageEntryRef<'_> {
            entry.as_ref()
        }
        self.entries.iter().map(map)
    }
}

impl PreimagesProvider for ImmutableInMemoryPreimages {
    type Error = Infallible;

    #[inline]
    fn nearest_lower_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(self.nearest_lower(image).cloned())
    }

    #[inline]
    fn nearest_upper_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        Ok(self.nearest_upper(image).cloned())
    }

    #[inline]
    fn exact_preimage(&self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        Ok(self.exact(image).map(|e| e.preimage().clone()))
    }

    #[inline]
    fn is_empty(&self) -> Result<bool, Self::Error> {
        Ok(self.entries.is_empty())
    }
}

impl PreimagesProviderMut for ImmutableInMemoryPreimages {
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

#[cfg(feature = "serde")]
impl ::serde::Serialize for ImmutableInMemoryPreimages {
    /// Serializes as a map of `image => preimage`, matching [`InMemoryPreimages`]'s representation.
    fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use ::serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.entries.len()))?;
        for entry in &self.entries {
            map.serialize_entry(entry.image_ref(), entry.preimage())?;
        }
        map.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> ::serde::Deserialize<'de> for ImmutableInMemoryPreimages {
    /// Deserializes from a map of `image => preimage`, matching [`InMemoryPreimages`]. The map's
    /// keys are already sorted and unique, so the entries need no re-sorting.
    fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map =
            <std::collections::BTreeMap<Image, Preimage> as ::serde::Deserialize>::deserialize(
                deserializer,
            )?;
        Ok(Self::from_sorted_unchecked(
            map.into_iter()
                .map(|(image, preimage)| PreimageEntry::new_unchecked(image, preimage))
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use alloy_primitives::{B256, Bytes, keccak256};

    use super::*;

    fn store() -> ImmutableInMemoryPreimages {
        // Insert out of order and with a duplicate to exercise sorting and deduplication.
        [b"hello".as_slice(), b"world", b"foo", b"hello"]
            .into_iter()
            .map(|bytes| PreimageEntry::new(Bytes::copy_from_slice(bytes)))
            .collect()
    }

    #[test]
    fn sorted_and_deduplicated() {
        let store = store();
        assert_eq!(store.len(), 3);
        assert!(
            store
                .as_slice()
                .windows(2)
                .all(|w| w[0].image_ref() < w[1].image_ref())
        );
    }

    #[test]
    fn exact_lookup() {
        let store = store();
        let hello = keccak256(b"hello");
        assert_eq!(
            store.exact_preimage(&hello).unwrap(),
            Some(Bytes::from_static(b"hello"))
        );
        assert_eq!(store.exact_preimage(&B256::ZERO).unwrap(), None);
    }

    #[test]
    fn nearest_lower_and_upper() {
        let store = store();
        let lowest = *store.as_slice().first().unwrap().image_ref();
        let highest = *store.as_slice().last().unwrap().image_ref();

        // Exact images resolve to themselves in both directions.
        assert_eq!(
            store
                .nearest_lower_preimage(&lowest)
                .unwrap()
                .unwrap()
                .image(),
            lowest
        );
        assert_eq!(
            store
                .nearest_upper_preimage(&highest)
                .unwrap()
                .unwrap()
                .image(),
            highest
        );

        // Below the smallest image there is no lower neighbor; above the largest, no upper.
        assert!(store.nearest_lower_preimage(&B256::ZERO).unwrap().is_none());
        assert!(
            store
                .nearest_upper_preimage(&B256::repeat_byte(0xff))
                .unwrap()
                .is_none()
        );

        // A probe strictly between the two smallest images snaps down to the first and up to the
        // second.
        let second = *store.as_slice()[1].image_ref();
        let between = {
            let mut bytes = lowest;
            // Increment the lowest image by one, which stays strictly below `second`.
            for byte in bytes.0.iter_mut().rev() {
                let (next, carry) = byte.overflowing_add(1);
                *byte = next;
                if !carry {
                    break;
                }
            }
            bytes
        };
        assert_eq!(
            store
                .nearest_lower_preimage(&between)
                .unwrap()
                .unwrap()
                .image(),
            lowest
        );
        assert_eq!(
            store
                .nearest_upper_preimage(&between)
                .unwrap()
                .unwrap()
                .image(),
            second
        );
    }

    #[test]
    fn empty_store() {
        let store = ImmutableInMemoryPreimages::new();
        assert!(store.is_empty());
        assert!(PreimagesProvider::is_empty(&store).unwrap());
        assert!(store.nearest_lower_preimage(&B256::ZERO).unwrap().is_none());
    }

    #[test]
    fn matches_btree_provider_on_random_data() {
        // Build a sizeable store so the prefix index spans many buckets, then check every lookup
        // variant against the BTreeMap-backed provider for both present and absent probes.
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            // SplitMix64: cheap deterministic pseudo-random bytes, no dev-dependency needed.
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };

        let mut reference = InMemoryPreimages::new();
        for _ in 0..2000 {
            reference.insert(Bytes::copy_from_slice(&next().to_be_bytes()));
        }
        let store = ImmutableInMemoryPreimages::from(reference.clone());
        assert!(
            store.prefix_bits() > 0,
            "index should span multiple buckets"
        );

        // Probe with stored images and with fresh (almost surely absent) random images.
        let mut probes: Vec<Image> = store.iter().map(|e| e.image()).collect();
        for _ in 0..2000 {
            probes.push(keccak256(next().to_be_bytes()));
        }

        for probe in probes {
            assert_eq!(
                store.exact_preimage(&probe).unwrap(),
                reference.exact_preimage(&probe).unwrap(),
            );
            assert_eq!(
                store.nearest_lower_preimage(&probe).unwrap(),
                reference.nearest_lower_preimage(&probe).unwrap(),
            );
            assert_eq!(
                store.nearest_upper_preimage(&probe).unwrap(),
                reference.nearest_upper_preimage(&probe).unwrap(),
            );
        }
    }

    #[test]
    fn from_in_memory_preserves_entries() {
        let mut db = InMemoryPreimages::new();
        let hello = db.insert(Bytes::from_static(b"hello"));
        let world = db.insert(Bytes::from_static(b"world"));

        let immutable = ImmutableInMemoryPreimages::from(db);
        assert_eq!(immutable.len(), 2);
        assert_eq!(
            immutable.exact_preimage(&hello).unwrap(),
            Some(Bytes::from_static(b"hello"))
        );
        assert_eq!(
            immutable.exact_preimage(&world).unwrap(),
            Some(Bytes::from_static(b"world"))
        );
    }
}
