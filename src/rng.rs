//! SplitMix64. Every draw derives from (seed, epoch, purpose), never from
//! thread state, so a run replays exactly at any thread count.

const GOLDEN_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const UNIT_SCALE: f64 = 1.0 / (1u64 << 53) as f64;
const UNIT_SHIFT: u32 = 11;

/// Keeps the randomness of unrelated tasks independent.
#[derive(Clone, Copy)]
pub enum Stream {
    Init = 1,
    Shuffle = 2,
    Mutate = 3,
    Census = 4,
}

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64, stream: Stream, epoch: u64, lane: u64) -> Self {
        let state = [stream as u64, epoch, lane]
            .iter()
            .fold(mix(seed), |state, &part| {
                mix(state.wrapping_add(GOLDEN_GAMMA) ^ part)
            });

        Self { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN_GAMMA);
        mix(self.state)
    }

    /// Uniform in 0..bound.
    pub fn below(&mut self, bound: usize) -> usize {
        ((self.next_u64() as u128 * bound as u128) >> u64::BITS) as usize
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> UNIT_SHIFT) as f64 * UNIT_SCALE
    }

    pub fn byte(&mut self) -> u8 {
        self.next_u64() as u8
    }

    pub fn bytes<const N: usize>(&mut self) -> [u8; N] {
        std::array::from_fn(|_| self.byte())
    }
}

/// SplitMix64 finaliser.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
