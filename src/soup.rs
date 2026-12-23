//! The soup: a fixed population of programs that meet in random pairs.
//!
//!   shuffle -> pair up -> join, execute, split -> write back -> mutate

use crate::rng::{Rng, Stream};
use crate::vm::{execute, join, split, CopyOps, NoTrace, Program, Tape, TAPE_LEN};

const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rules {
    pub seed: u64,
    pub mutation_rate: f64,
    pub copy_ops: CopyOps,
}

pub struct Soup {
    rules: Rules,
    threads: usize,
    epoch: u64,
    programs: Vec<Program>,
    order: Vec<u32>,
    tapes: Vec<Tape>,
}

impl Soup {
    pub fn random(rules: Rules, size: usize, threads: usize) -> Self {
        let mut rng = Rng::new(rules.seed, Stream::Init, 0, 0);
        let programs = (0..size).map(|_| rng.bytes()).collect();

        Self::restore(rules, 0, programs, threads)
    }

    /// Resumes from a saved state.
    pub fn restore(rules: Rules, epoch: u64, programs: Vec<Program>, threads: usize) -> Self {
        assert!(programs.len() % 2 == 0, "programs meet in pairs");

        Self {
            rules,
            threads,
            epoch,
            order: vec![0; programs.len()],
            tapes: vec![[0; TAPE_LEN]; programs.len() / 2],
            programs,
        }
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn programs(&self) -> &[Program] {
        &self.programs
    }

    /// Overwrites one program, to seed a known replicator.
    pub fn plant(&mut self, slot: usize, program: Program) {
        self.programs[slot] = program;
    }

    pub fn advance(&mut self) {
        self.shuffle();
        self.interact();
        self.write_back();
        self.mutate();
        self.epoch += 1;
    }

    /// Fingerprint of the full state, for comparing runs.
    pub fn digest(&self) -> u64 {
        self.programs
            .as_flattened()
            .iter()
            .fold(FNV_OFFSET, |hash, &byte| {
                (hash ^ byte as u64).wrapping_mul(FNV_PRIME)
            })
    }

    /// Fisher-Yates from the identity, so the order depends on the epoch alone
    /// and a restored run pairs programs exactly as the original did.
    fn shuffle(&mut self) {
        let mut rng = Rng::new(self.rules.seed, Stream::Shuffle, self.epoch, 0);

        for (slot, entry) in self.order.iter_mut().enumerate() {
            *entry = slot as u32;
        }

        for last in (1..self.order.len()).rev() {
            self.order.swap(last, rng.below(last + 1));
        }
    }

    fn interact(&mut self) {
        let chunk = self.tapes.len().div_ceil(self.threads);
        let programs = &self.programs;
        let copy_ops = self.rules.copy_ops;

        std::thread::scope(|scope| {
            let work = self.tapes.chunks_mut(chunk).zip(self.order.chunks(2 * chunk));

            for (tapes, order) in work {
                scope.spawn(move || {
                    for (tape, pair) in tapes.iter_mut().zip(order.chunks_exact(2)) {
                        *tape = join(&programs[pair[0] as usize], &programs[pair[1] as usize]);
                        execute(tape, copy_ops, &mut NoTrace);
                    }
                });
            }
        });
    }

    fn write_back(&mut self) {
        for (tape, pair) in self.tapes.iter().zip(self.order.chunks_exact(2)) {
            let (left, right) = split(tape);
            self.programs[pair[0] as usize] = left;
            self.programs[pair[1] as usize] = right;
        }
    }

    /// Gives every byte the same chance of being replaced by a random one.
    /// Draws the gap to the next hit instead of testing millions of bytes.
    fn mutate(&mut self) {
        if self.rules.mutation_rate <= 0.0 {
            return;
        }

        let mut rng = Rng::new(self.rules.seed, Stream::Mutate, self.epoch, 0);
        let log_miss = (1.0 - self.rules.mutation_rate).ln();
        let gap = move |rng: &mut Rng| ((1.0 - rng.unit()).ln() / log_miss) as usize;

        let cells = self.programs.as_flattened_mut();
        let mut cell = gap(&mut rng);

        while cell < cells.len() {
            cells[cell] = rng.byte();
            cell += 1 + gap(&mut rng);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::PROGRAM_LEN;

    const SIZE: usize = 1 << 10;
    const EPOCHS: usize = 20;
    const RATE: f64 = 0.01;

    fn rules(seed: u64) -> Rules {
        Rules {
            seed,
            mutation_rate: RATE,
            copy_ops: CopyOps::Enabled,
        }
    }

    fn digest_after(seed: u64, threads: usize) -> u64 {
        let mut soup = Soup::random(rules(seed), SIZE, threads);
        (0..EPOCHS).for_each(|_| soup.advance());
        soup.digest()
    }

    #[test]
    fn thread_count_changes_nothing() {
        let single = digest_after(7, 1);
        assert_eq!(single, digest_after(7, 3));
        assert_eq!(single, digest_after(7, 4));
    }

    #[test]
    fn seeds_differ() {
        assert_ne!(digest_after(7, 1), digest_after(8, 1));
    }

    #[test]
    fn restored_run_matches_original() {
        let mut whole = Soup::random(rules(7), SIZE, 2);
        (0..EPOCHS).for_each(|_| whole.advance());
        let mut resumed = Soup::restore(rules(7), whole.epoch(), whole.programs().to_vec(), 2);

        (0..EPOCHS).for_each(|_| whole.advance());
        (0..EPOCHS).for_each(|_| resumed.advance());
        assert_eq!(whole.digest(), resumed.digest());
    }

    #[test]
    fn mutation_hits_expected_share() {
        let mut soup = Soup::random(rules(7), SIZE, 1);
        let before = soup.programs().to_vec();
        soup.mutate();

        let changed = before
            .as_flattened()
            .iter()
            .zip(soup.programs().as_flattened())
            .filter(|(old, new)| old != new)
            .count();
        let expected = (SIZE * PROGRAM_LEN) as f64 * RATE;
        assert!((changed as f64 - expected).abs() < 0.2 * expected, "{changed}");
    }
}
