//! The refinement's hash maps and sets of node-index keys, under a hasher that costs a few instructions (row
//! mesher-speed).

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};

/// A map with [`Fast`].
pub(crate) type FastMap<K, V> = HashMap<K, V, Fast>;
/// A set with [`Fast`].
pub(crate) type FastSet<K> = HashSet<K, Fast>;

/// The multiply-rotate hasher of `rumi-mesh-surf`'s `refine` (row uv-step6-speed), for keys that are node, tet or cell
/// numbers: each word is folded in as `(h rotl 5 xor w) * K`, `K` an odd 64-bit constant (the golden ratio's fraction).
/// The std hasher's keyed SipHash was 22 to 26% of the refinement on NIST stc_08, ftc_11 and ctc_02. It changes no mesh:
/// nothing the refinement does depends on the order of a map, which std's random keys already changed on every run.
#[derive(Clone)]
pub(crate) struct Fold {
    h: u64,
    #[cfg(test)]
    sip: Option<std::collections::hash_map::DefaultHasher>,
}

impl Fold {
    const K: u64 = 0x9e37_79b9_7f4a_7c15;

    fn add(&mut self, w: u64) {
        self.h = (self.h.rotate_left(5) ^ w).wrapping_mul(Self::K);
    }
}

impl Hasher for Fold {
    fn write(&mut self, bytes: &[u8]) {
        #[cfg(test)]
        if let Some(sip) = &mut self.sip {
            return sip.write(bytes);
        }
        for chunk in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(w));
        }
    }

    fn write_u32(&mut self, n: u32) {
        #[cfg(test)]
        if let Some(sip) = &mut self.sip {
            return sip.write_u32(n);
        }
        self.add(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        #[cfg(test)]
        if let Some(sip) = &mut self.sip {
            return sip.write_usize(n);
        }
        self.add(n as u64);
    }

    fn finish(&self) -> u64 {
        #[cfg(test)]
        if let Some(sip) = &self.sip {
            return sip.finish();
        }
        self.h
    }
}

/// Builds [`Fold`].
#[derive(Clone, Copy)]
#[cfg_attr(not(test), derive(Default))]
pub(crate) struct Fast {
    #[cfg(test)]
    sip: bool,
}

#[cfg(test)]
impl Default for Fast {
    fn default() -> Self {
        Fast {
            sip: SIP.with(|s| s.get()),
        }
    }
}

impl BuildHasher for Fast {
    type Hasher = Fold;

    fn build_hasher(&self) -> Fold {
        Fold {
            h: 0,
            #[cfg(test)]
            sip: self.sip.then(Default::default),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test only: a map made while this is set hashes with std's SipHash, as before the speed-up.
    pub(crate) static SIP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given the sorted corners of the six tets of every cell of a grid of 32^3 cells, keys as the driver's; when they are
    /// put in 2^16 buckets by the hash's low bits, and in the 2^7 groups its top bits tell apart; then the fullest bucket and
    /// the fullest group hold at most twice what they hold under std's hasher.
    /// oracle: metamorphic std's SipHash with its fixed keys, which spreads any keys as chance does
    #[test]
    fn the_hash_spreads_tet_keys_as_std_does() {
        let n = 33;
        let id = |c: [u32; 3]| c[0] + n * (c[1] + n * c[2]);
        let mut keys = Vec::new();
        for x in 0..n - 1 {
            for y in 0..n - 1 {
                for z in 0..n - 1 {
                    for walk in [
                        [0, 1, 2],
                        [0, 2, 1],
                        [1, 0, 2],
                        [1, 2, 0],
                        [2, 0, 1],
                        [2, 1, 0],
                    ] {
                        let mut at = [x, y, z];
                        let mut key = [id(at); 4];
                        for (k, axis) in walk.into_iter().enumerate() {
                            at[axis] += 1;
                            key[k + 1] = id(at);
                        }
                        key.sort_unstable();
                        keys.push(key);
                    }
                }
            }
        }
        let fullest = |sip: bool, bucket: &dyn Fn(u64) -> usize| {
            let mut count = vec![0usize; 1 << 16];
            for key in &keys {
                count[bucket(Fast { sip }.hash_one(key))] += 1;
            }
            count.into_iter().max().expect("buckets")
        };
        let low = |h: u64| (h & 0xffff) as usize;
        let top = |h: u64| (h >> 57) as usize;
        for bucket in [&low as &dyn Fn(u64) -> usize, &top] {
            let (ours, std) = (fullest(false, bucket), fullest(true, bucket));
            assert!(ours <= 2 * std, "{ours} against {std}");
        }
    }
}
