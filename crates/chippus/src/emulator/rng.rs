use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

pub trait RngSource {
    fn next_u8(&mut self) -> u8;
}

#[derive(Debug, Clone)]
pub struct SplitMix64Rng {
    state: u64,
}

impl SplitMix64Rng {
    pub const fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn from_entropy() -> Self {
        let mut hasher = RandomState::new().build_hasher();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        hasher.write_u128(nanos);
        Self::from_seed(hasher.finish())
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl Default for SplitMix64Rng {
    fn default() -> Self {
        Self::from_entropy()
    }
}

impl RngSource for SplitMix64Rng {
    fn next_u8(&mut self) -> u8 {
        (self.next_u64() >> 56) as u8
    }
}
