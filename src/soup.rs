//! The soup: a fixed population of programs that meet in random pairs.
//!
//!   shuffle -> pair up -> join, execute, split -> write back -> mutate

use crate::rng::{Rng, Stream};
use crate::vm::{
    execute, join, split, CopyOps, NoTrace, OriginTrace, Program, Tape, PROGRAM_LEN, TAPE_LEN,
};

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

    /// Same result as `advance`, but also records where every byte came from.
    pub fn advance_traced(&mut self, births: &mut Births) {
        self.shuffle();
        self.interact_traced(&mut births.traces);
        self.write_back();
        births.follow(&self.order);

        let born = self.epoch + 1;
        self.mutate_with(|cell| births.renew(cell, born));
        self.epoch = born;
    }

    /// The (left, right) slots that `slot` was part of in the last epoch.
    pub fn last_pair(&self, slot: usize) -> (usize, usize) {
        let at = self
            .order
            .iter()
            .position(|&entry| entry as usize == slot)
            .expect("every slot is in the order");
        let left = at - at % 2;

        (self.order[left] as usize, self.order[left + 1] as usize)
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

    fn interact_traced(&mut self, traces: &mut [OriginTrace]) {
        let chunk = self.tapes.len().div_ceil(self.threads);
        let programs = &self.programs;
        let copy_ops = self.rules.copy_ops;

        std::thread::scope(|scope| {
            let work = self
                .tapes
                .chunks_mut(chunk)
                .zip(traces.chunks_mut(chunk))
                .zip(self.order.chunks(2 * chunk));

            for ((tapes, traces), order) in work {
                scope.spawn(move || {
                    for ((tape, trace), pair) in
                        tapes.iter_mut().zip(traces).zip(order.chunks_exact(2))
                    {
                        *tape = join(&programs[pair[0] as usize], &programs[pair[1] as usize]);
                        *trace = OriginTrace::new();
                        execute(tape, copy_ops, trace);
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
        self.mutate_with(|_| {});
    }

    fn mutate_with(&mut self, mut on_hit: impl FnMut(usize)) {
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
            on_hit(cell);
            cell += 1 + gap(&mut rng);
        }
    }
}

/// When and where a byte entered the soup: at the start or by mutation.
/// Copies keep the birth of the byte they copy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Birth {
    /// 0 for bytes of the initial soup.
    pub epoch: u32,
    /// Index over the whole soup: slot * PROGRAM_LEN + offset.
    pub cell: u32,
}

pub struct Births {
    programs: Vec<[Birth; PROGRAM_LEN]>,
    traces: Vec<OriginTrace>,
}

impl Births {
    /// For a soup of `size` programs that has not run yet.
    pub fn new(size: usize) -> Self {
        let newborn = |slot: usize| {
            std::array::from_fn(|offset| Birth {
                epoch: 0,
                cell: (slot * PROGRAM_LEN + offset) as u32,
            })
        };

        Self {
            programs: (0..size).map(newborn).collect(),
            traces: vec![OriginTrace::new(); size / 2],
        }
    }

    pub fn of(&self, slot: usize) -> &[Birth; PROGRAM_LEN] {
        &self.programs[slot]
    }

    /// Moves births the way the last interactions moved bytes.
    fn follow(&mut self, order: &[u32]) {
        for (trace, pair) in self.traces.iter().zip(order.chunks_exact(2)) {
            let slots = [pair[0] as usize, pair[1] as usize];
            let before = slots.map(|slot| self.programs[slot]);

            for (half, &slot) in slots.iter().enumerate() {
                self.programs[slot] = std::array::from_fn(|offset| {
                    let origin = trace.origin(half * PROGRAM_LEN + offset);
                    before[origin / PROGRAM_LEN][origin % PROGRAM_LEN]
                });
            }
        }
    }

    fn renew(&mut self, cell: usize, epoch: u64) {
        self.programs.as_flattened_mut()[cell] = Birth {
            epoch: epoch as u32,
            cell: cell as u32,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn tracing_changes_nothing() {
        let mut plain = Soup::random(rules(7), SIZE, 3);
        let mut traced = Soup::random(rules(7), SIZE, 3);
        let mut births = Births::new(SIZE);

        (0..EPOCHS).for_each(|_| plain.advance());
        (0..EPOCHS).for_each(|_| traced.advance_traced(&mut births));
        assert_eq!(plain.digest(), traced.digest());
    }

    #[test]
    fn births_point_at_the_source_byte() {
        // With no `+`, `-` or mutation, bytes can only be copied, so each must
        // equal the byte at its birthplace.
        const NOOP: u8 = b'~';

        let mut still = rules(7);
        still.mutation_rate = 0.0;
        let mut soup = Soup::random(still, SIZE, 2);
        for byte in soup.programs.as_flattened_mut() {
            if b"+-".contains(byte) {
                *byte = NOOP;
            }
        }

        let start = soup.programs().to_vec();
        let mut births = Births::new(SIZE);
        (0..EPOCHS).for_each(|_| soup.advance_traced(&mut births));

        let mut moved = 0;
        for (slot, program) in soup.programs().iter().enumerate() {
            for (offset, birth) in births.of(slot).iter().enumerate() {
                let source = birth.cell as usize;
                assert_eq!(program[offset], start.as_flattened()[source]);
                moved += usize::from(source != slot * PROGRAM_LEN + offset);
            }
        }

        assert!(moved > SIZE, "only {moved} bytes moved");
    }

    #[test]
    fn last_pair_holds_the_slot() {
        let mut soup = Soup::random(rules(7), SIZE, 1);
        soup.advance();
        let (left, right) = soup.last_pair(5);
        assert!(left == 5 || right == 5);
        assert_eq!(soup.last_pair(left), soup.last_pair(right));
    }
}
