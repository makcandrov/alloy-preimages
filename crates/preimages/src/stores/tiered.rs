use alloc::vec::Vec;
use core::{cmp::Ordering, convert::Infallible};

use alloy_primitives::U256;

use crate::{
    Image, Preimage, PreimageEntry, PreimageEntryRef, PreimagesProvider, PreimagesWriterMut,
    forward_preimages_provider_mut,
    stores::{ImmutablePreimages, InMemoryPreimages},
};

/// Default number of buffered entries that triggers a freeze.
///
/// At this size a [`BTreeMap`](alloc::collections::BTreeMap)-backed lookup costs roughly 100ns, so
/// the buffer is folded into the frozen tier before it grows slower than that.
pub const DEFAULT_FREEZE_THRESHOLD: usize = 65_536;

/// Default `safety_distance`: frozen-tier answers within `2^64` of the query skip the buffer.
pub const DEFAULT_SAFETY_DISTANCE: U256 = U256::from_limbs([u64::MAX, 0, 0, 0]);

/// A two-tier provider that keeps lookups fast as it grows.
///
/// Entries accumulate in a small mutable `buffer` ([`InMemoryPreimages`]). Once the buffer reaches
/// `freeze_threshold` entries it is merged into a `frozen` snapshot
/// ([`ImmutablePreimages`]), which answers lookups in near-constant time, and the buffer
/// starts over. So the buffer stays small (fast fallback) while the bulk of the data lives in the
/// frozen tier (fast primary lookups), keeping query latency roughly flat regardless of total size.
///
/// # Lookups
///
/// The frozen tier is consulted first. For [`exact_preimage`](PreimagesProvider::exact_preimage) a
/// frozen hit is conclusive; a miss falls through to the buffer. For the nearest-neighbour queries
/// the frozen answer is only conclusive when nothing in the buffer could be closer — see
/// `safety_distance`.
///
/// # `safety_distance`
///
/// A nearest-neighbour answer from the frozen tier might be wrong if a more recent buffer entry
/// sits between it and the query. If the frozen answer is within `safety_distance` of the query,
/// the buffer is skipped and the frozen answer is returned directly. This is exact (and the only
/// fully sound setting) at `U256::ZERO`, where the fast path triggers only on an exact image match.
///
/// A positive value trades a small probability of a stale nearest-neighbour result for fewer buffer
/// lookups: it assumes independent keccak256 images are spread farther apart than the threshold,
/// which holds for honest data but not for adversarially crafted images. It never affects
/// [`exact_preimage`](PreimagesProvider::exact_preimage).
#[derive(Debug, Clone)]
pub struct TieredPreimages {
    frozen: ImmutablePreimages,
    buffer: InMemoryPreimages,
    freeze_threshold: usize,
    safety_distance: U256,
}

impl TieredPreimages {
    /// Creates an empty store with the [default freeze threshold](DEFAULT_FREEZE_THRESHOLD) and
    /// [default safety distance](DEFAULT_SAFETY_DISTANCE).
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(DEFAULT_FREEZE_THRESHOLD, DEFAULT_SAFETY_DISTANCE)
    }

    /// Creates an empty store with a custom freeze threshold and safety distance.
    ///
    /// A `freeze_threshold` of `0` disables automatic freezing (entries stay in the buffer).
    #[inline]
    #[must_use]
    pub fn with_config(freeze_threshold: usize, safety_distance: U256) -> Self {
        Self {
            frozen: ImmutablePreimages::new(),
            buffer: InMemoryPreimages::new(),
            freeze_threshold,
            safety_distance,
        }
    }

    /// Total number of distinct entries across both tiers.
    ///
    /// Re-inserting an already-frozen image counts twice until the next freeze deduplicates it.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.frozen.len() + self.buffer.len()
    }

    /// Returns `true` if both tiers are empty.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.frozen.is_empty() && self.buffer.is_empty()
    }

    /// Number of entries currently in the frozen tier.
    #[inline]
    #[must_use]
    pub fn frozen_len(&self) -> usize {
        self.frozen.len()
    }

    /// Number of entries currently in the mutable buffer.
    #[inline]
    #[must_use]
    pub fn buffer_len(&self) -> usize {
        self.buffer.len()
    }

    /// Hashes `preimage`, inserts it into the buffer, and freezes if the buffer is now full.
    #[inline]
    pub fn insert(&mut self, preimage: Preimage) -> Image {
        let image = self.buffer.insert(preimage);
        self.maybe_freeze();
        image
    }

    /// Merges the buffer into the frozen tier and empties the buffer.
    ///
    /// Both tiers are already sorted by image, so this is a linear merge with no re-sort.
    pub fn freeze(&mut self) {
        if self.buffer.is_empty() {
            return;
        }
        let buffer = core::mem::take(&mut self.buffer);
        let merged = merge_sorted(self.frozen.as_slice(), buffer);
        self.frozen = ImmutablePreimages::from_sorted_iter_unchecked(merged);
    }

    #[inline]
    fn maybe_freeze(&mut self) {
        if self.freeze_threshold != 0 && self.buffer.len() >= self.freeze_threshold {
            self.freeze();
        }
    }
}

/// Linear merge of two image-sorted runs, keeping the buffer entry on duplicate images.
fn merge_sorted(frozen: &[PreimageEntry], buffer: InMemoryPreimages) -> Vec<PreimageEntry> {
    let mut out = Vec::with_capacity(frozen.len() + buffer.len());
    let mut fi = 0;
    let mut buf = buffer.into_iter().peekable();
    while fi < frozen.len() {
        match buf.peek() {
            Some(be) => match frozen[fi].image_ref().cmp(be.image_ref()) {
                Ordering::Less => {
                    out.push(frozen[fi].clone());
                    fi += 1;
                }
                Ordering::Greater => out.push(buf.next().unwrap()),
                Ordering::Equal => {
                    out.push(buf.next().unwrap());
                    fi += 1;
                }
            },
            None => {
                out.push(frozen[fi].clone());
                fi += 1;
            }
        }
    }
    out.extend(buf);
    out
}

/// Of two `nearest_lower` candidates (both `<= query`), the one with the larger image.
fn keep_lower(a: Option<PreimageEntry>, b: Option<PreimageEntry>) -> Option<PreimageEntry> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a.image_ref() >= b.image_ref() { a } else { b }),
        (a, b) => a.or(b),
    }
}

/// Of two `nearest_upper` candidates (both `>= query`), the one with the smaller image.
fn keep_upper(a: Option<PreimageEntry>, b: Option<PreimageEntry>) -> Option<PreimageEntry> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a.image_ref() <= b.image_ref() { a } else { b }),
        (a, b) => a.or(b),
    }
}

impl Default for TieredPreimages {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl PreimagesProvider for TieredPreimages {
    type Error = Infallible;

    fn nearest_lower_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        let frozen = self.frozen.nearest_lower_preimage(image)?;
        if let Some(entry) = &frozen {
            let distance = U256::from_be_bytes(image.0) - entry.image_u256();
            if distance <= self.safety_distance {
                return Ok(frozen);
            }
        }
        let buffered = self.buffer.nearest_lower_preimage(image)?;
        Ok(keep_lower(frozen, buffered))
    }

    fn nearest_upper_preimage(&self, image: &Image) -> Result<Option<PreimageEntry>, Self::Error> {
        let frozen = self.frozen.nearest_upper_preimage(image)?;
        if let Some(entry) = &frozen {
            let distance = entry.image_u256() - U256::from_be_bytes(image.0);
            if distance <= self.safety_distance {
                return Ok(frozen);
            }
        }
        let buffered = self.buffer.nearest_upper_preimage(image)?;
        Ok(keep_upper(frozen, buffered))
    }

    fn exact_preimage(&self, image: &Image) -> Result<Option<Preimage>, Self::Error> {
        if let Some(preimage) = self.frozen.exact_preimage(image)? {
            return Ok(Some(preimage));
        }
        self.buffer.exact_preimage(image)
    }

    fn is_empty(&self) -> Result<bool, Self::Error> {
        Ok(self.is_empty())
    }
}

forward_preimages_provider_mut!(TieredPreimages);

impl PreimagesWriterMut for TieredPreimages {
    type Error = Infallible;

    fn write_preimages_mut<'a>(
        &mut self,
        preimages: impl IntoIterator<Item = impl Into<PreimageEntryRef<'a>>>,
    ) -> Result<(), Self::Error> {
        for entry in preimages {
            self.buffer.insert_entry_ref(entry.into());
            self.maybe_freeze();
        }
        Ok(())
    }

    fn write_preimage_entry_mut<'a>(
        &mut self,
        entry: impl Into<PreimageEntryRef<'a>>,
    ) -> Result<(), Self::Error> {
        self.buffer.insert_entry_ref(entry.into());
        self.maybe_freeze();
        Ok(())
    }
}

impl FromIterator<PreimageEntry> for TieredPreimages {
    fn from_iter<T: IntoIterator<Item = PreimageEntry>>(iter: T) -> Self {
        let mut store = Self::new();
        for entry in iter {
            store.buffer.insert_entry(entry);
            store.maybe_freeze();
        }
        store
    }
}

impl<'a> FromIterator<&'a PreimageEntry> for TieredPreimages {
    fn from_iter<T: IntoIterator<Item = &'a PreimageEntry>>(iter: T) -> Self {
        iter.into_iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use alloy_primitives::{Bytes, keccak256};

    use super::*;

    fn splitmix(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    #[test]
    fn matches_btree_provider_across_freezes() {
        // Small freeze threshold so the data spans many frozen merges plus a live buffer.
        let mut tiered = TieredPreimages::with_config(64, U256::ZERO);
        let mut reference = InMemoryPreimages::new();
        let mut state = 0x1234_5678u64;

        for _ in 0..5_000 {
            let preimage = Bytes::copy_from_slice(&splitmix(&mut state).to_be_bytes());
            tiered.insert(preimage.clone());
            reference.insert(preimage);
        }
        assert!(tiered.frozen_len() > 0 && tiered.buffer_len() > 0);
        assert_eq!(tiered.len(), reference.len());

        let mut probes: Vec<Image> = reference.iter().map(|e| e.image()).collect();
        for _ in 0..5_000 {
            probes.push(keccak256(splitmix(&mut state).to_be_bytes()));
        }
        for probe in probes {
            assert_eq!(
                tiered.exact_preimage(&probe).unwrap(),
                reference.exact_preimage(&probe).unwrap(),
            );
            assert_eq!(
                tiered.nearest_lower_preimage(&probe).unwrap(),
                reference.nearest_lower_preimage(&probe).unwrap(),
            );
            assert_eq!(
                tiered.nearest_upper_preimage(&probe).unwrap(),
                reference.nearest_upper_preimage(&probe).unwrap(),
            );
        }
    }

    #[test]
    fn empty_store() {
        let store = TieredPreimages::new();
        assert!(store.is_empty());
        assert!(PreimagesProvider::is_empty(&store).unwrap());
        assert_eq!(store.nearest_lower_preimage(&Image::ZERO).unwrap(), None);
    }

    #[test]
    fn manual_freeze_is_idempotent_on_empty_buffer() {
        let mut store = TieredPreimages::new();
        store.insert(Bytes::from_static(b"hello"));
        store.freeze();
        let frozen = store.frozen_len();
        assert_eq!(frozen, 1);
        store.freeze();
        assert_eq!(store.frozen_len(), 1);
        assert_eq!(store.buffer_len(), 0);
    }
}
