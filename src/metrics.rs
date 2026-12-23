//! Cheap whole-soup statistics.

use std::collections::HashMap;

use crate::vm::Program;

const BYTE_VALUES: usize = 256;
const MIN_MATCH: usize = 4;

/// Bounds the work per byte. Without it, a uniform soup costs O(n^2).
const MAX_MATCH: usize = 256;

/// Programs used for the compression estimate. Pairing is well mixed, so any
/// slots make a fair sample.
const SAMPLE: usize = 1 << 14;

const TABLE_BITS: u32 = 20;
const EMPTY: u32 = u32::MAX;
const HASH_MULTIPLIER: u32 = 0x9E37_79B1;

pub struct Metrics {
    /// Shannon entropy, in bits per byte.
    pub entropy: f64,
    /// Entropy minus compressed bits per byte: structure beyond byte counts.
    /// About 0 for noise. The paper compresses with brotli -q2; this uses a
    /// small LZ77 size estimate, so absolute values differ.
    pub high_order: f64,
    pub distinct: usize,
    /// Copies of the most common program.
    pub top_count: usize,
}

pub fn measure(programs: &[Program]) -> Metrics {
    let entropy = shannon_entropy(programs.as_flattened());
    let sample = programs[..programs.len().min(SAMPLE)].as_flattened();
    let sample_entropy = shannon_entropy(sample);

    let mut counts: HashMap<&Program, usize> = HashMap::with_capacity(programs.len());
    for program in programs {
        *counts.entry(program).or_default() += 1;
    }

    Metrics {
        entropy,
        high_order: sample_entropy - lz_bits_per_byte(sample, sample_entropy),
        distinct: counts.len(),
        top_count: counts.values().copied().max().unwrap_or(0),
    }
}

fn shannon_entropy(bytes: &[u8]) -> f64 {
    let mut counts = [0usize; BYTE_VALUES];
    for &byte in bytes {
        counts[byte as usize] += 1;
    }

    counts
        .iter()
        .filter(|&&count| count > 0)
        .map(|&count| {
            let share = count as f64 / bytes.len() as f64;
            -share * share.log2()
        })
        .sum()
}

/// Estimates the LZ77 size without encoding. A literal costs the byte entropy;
/// a match costs roughly its distance and length in bits.
fn lz_bits_per_byte(bytes: &[u8], literal_bits: f64) -> f64 {
    let mut last_seen = vec![EMPTY; 1 << TABLE_BITS];
    let mut bits = 0.0;
    let mut at = 0;

    while at + MIN_MATCH <= bytes.len() {
        let slot = hash(&bytes[at..at + MIN_MATCH]);
        let earlier = std::mem::replace(&mut last_seen[slot], at as u32);

        let length = match earlier {
            EMPTY => 0,
            _ => match_length(bytes, earlier as usize, at),
        };
        let match_bits = ((at - earlier.min(at as u32) as usize + 1) as f64).log2()
            + 2.0 * (length.max(1) as f64).log2();

        if length < MIN_MATCH || match_bits >= literal_bits * length as f64 {
            bits += literal_bits;
            at += 1;
            continue;
        }

        bits += match_bits;
        at += length;
    }

    bits += literal_bits * (bytes.len() - at) as f64;
    bits / bytes.len() as f64
}

fn hash(prefix: &[u8]) -> usize {
    let word = u32::from_le_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]);
    (word.wrapping_mul(HASH_MULTIPLIER) >> (u32::BITS - TABLE_BITS)) as usize
}

fn match_length(bytes: &[u8], earlier: usize, at: usize) -> usize {
    bytes[at..]
        .iter()
        .zip(&bytes[earlier..])
        .take(MAX_MATCH)
        .take_while(|(new, old)| new == old)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{Rng, Stream};

    const SIZE: usize = 1 << 12;

    fn noise() -> Vec<Program> {
        let mut rng = Rng::new(5, Stream::Init, 0, 0);
        (0..SIZE).map(|_| rng.bytes()).collect()
    }

    #[test]
    fn noise_has_no_structure() {
        let metrics = measure(&noise());
        assert!(metrics.entropy > 7.99);
        assert!(metrics.high_order.abs() < 0.05, "{}", metrics.high_order);
        assert_eq!((metrics.distinct, metrics.top_count), (SIZE, 1));
    }

    #[test]
    fn copies_raise_high_order() {
        let mut programs = noise();
        let (sources, copies) = programs.split_at_mut(SIZE / 2);
        copies.copy_from_slice(sources);

        let metrics = measure(&programs);
        assert!(metrics.high_order > 3.0, "{}", metrics.high_order);
        assert_eq!((metrics.distinct, metrics.top_count), (SIZE / 2, 2));
    }

    #[test]
    fn uniform_soup_is_not_structure() {
        // One repeated byte: entropy is 0, so there is nothing to exceed.
        let metrics = measure(&vec![[7; 64]; SIZE]);
        assert!(metrics.high_order.abs() < 0.05, "{}", metrics.high_order);
    }
}
