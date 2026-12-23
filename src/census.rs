//! Counts programs that really replicate, by testing them.
//!
//! A program passes if its lineage survives several generations. Each
//! generation gets a fresh random partner, so nothing else can help it copy:
//!
//!   [parent | random] -> run -> [ ... | child]
//!   [child  | random] -> run -> [ ... | grandchild]   ...
//!
//! Inheritance is traced by byte origin, not by content. A soup that fills up
//! with one repeated byte compresses well but does not pass.

use crate::rng::{Rng, Stream};
use crate::soup::Soup;
use crate::vm::{execute, join, split, CopyOps, OriginTrace, Program, PROGRAM_LEN};

const GENERATIONS: usize = 4;

/// Distinct founder bytes that every descendant must still carry.
const MIN_INHERITED: usize = PROGRAM_LEN / 4;

const TRIALS: usize = 16;
const MIN_SURVIVALS: usize = TRIALS / 2;

pub struct Census {
    pub replicators: usize,
    /// Lowest slot that holds a replicator.
    pub first: Option<usize>,
}

/// Uses its own random stream, so taking a census never alters the soup.
pub fn take_census(soup: &Soup, threads: usize) -> Census {
    let rules = soup.rules();
    let programs = soup.programs();
    let chunk = programs.len().div_ceil(threads);

    let test_slot = move |slot: usize| {
        let mut rng = Rng::new(rules.seed, Stream::Census, soup.epoch(), slot as u64);
        is_replicator(&programs[slot], rules.copy_ops, &mut rng)
    };

    let hits: Vec<usize> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..programs.len())
            .step_by(chunk)
            .map(|start| {
                let end = (start + chunk).min(programs.len());
                scope.spawn(move || (start..end).filter(|&s| test_slot(s)).collect::<Vec<_>>())
            })
            .collect();

        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("census worker panicked"))
            .collect()
    });

    Census {
        replicators: hits.len(),
        first: hits.first().copied(),
    }
}

pub fn is_replicator(program: &Program, copy_ops: CopyOps, rng: &mut Rng) -> bool {
    // Nearly every program fails the first trial, which keeps a census cheap.
    if !lineage_survives(program, copy_ops, rng) {
        return false;
    }

    let survivals = (1..TRIALS)
        .filter(|_| lineage_survives(program, copy_ops, rng))
        .count();

    survivals + 1 >= MIN_SURVIVALS
}

fn lineage_survives(founder: &Program, copy_ops: CopyOps, rng: &mut Rng) -> bool {
    let mut parent = *founder;
    let mut ancestry: [Option<usize>; PROGRAM_LEN] = std::array::from_fn(Some);

    for _ in 0..GENERATIONS {
        let mut tape = join(&parent, &rng.bytes());
        let mut trace = OriginTrace::new();
        execute(&mut tape, copy_ops, &mut trace);

        // Bytes that came from the random partner have no founder ancestry.
        let inherited = std::array::from_fn(|cell| {
            let origin = trace.origin(PROGRAM_LEN + cell);
            ancestry.get(origin).copied().flatten()
        });

        if count_distinct(&inherited) < MIN_INHERITED {
            return false;
        }

        ancestry = inherited;
        parent = split(&tape).1;
    }

    true
}

fn count_distinct(ancestry: &[Option<usize>; PROGRAM_LEN]) -> usize {
    let mut seen = [false; PROGRAM_LEN];
    ancestry.iter().flatten().for_each(|&cell| seen[cell] = true);
    seen.iter().filter(|&&hit| hit).count()
}

/// The hand-written replicator: a palindrome that copies itself backwards
/// into its partner, one byte per loop.
pub fn known_replicator() -> Program {
    const HEAD: &[u8] = b"[[{.>]-]";
    const FILLER: u8 = b'|';

    let mut program = [FILLER; PROGRAM_LEN];

    for (cell, &op) in HEAD.iter().enumerate() {
        program[cell] = op;
        program[PROGRAM_LEN - 1 - cell] = op;
    }

    program
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soup::Rules;

    const SIZE: usize = 1 << 12;
    const THREADS: usize = 4;

    fn test_rng() -> Rng {
        Rng::new(1, Stream::Census, 0, 0)
    }

    fn soup_with(copy_ops: CopyOps) -> Soup {
        let rules = Rules {
            seed: 3,
            mutation_rate: 0.000_24,
            copy_ops,
        };
        Soup::random(rules, SIZE, THREADS)
    }

    #[test]
    fn known_replicator_passes() {
        assert!(is_replicator(&known_replicator(), CopyOps::Enabled, &mut test_rng()));
    }

    #[test]
    fn it_fails_without_copy_ops() {
        assert!(!is_replicator(&known_replicator(), CopyOps::Disabled, &mut test_rng()));
    }

    #[test]
    fn copying_one_byte_is_not_enough() {
        // Fills the partner with copies of its own first byte.
        let mut filler = [b'|'; PROGRAM_LEN];
        filler[..4].copy_from_slice(b"[{.]");
        assert!(!is_replicator(&filler, CopyOps::Enabled, &mut test_rng()));
    }

    #[test]
    fn a_broken_child_fails() {
        // Copies itself backwards but is no palindrome, so the child is inert.
        let mut one_shot = [b'|'; PROGRAM_LEN];
        one_shot[..5].copy_from_slice(b"[{.>]");
        assert!(!is_replicator(&one_shot, CopyOps::Enabled, &mut test_rng()));
    }

    #[test]
    fn planted_replicator_takes_over() {
        // As the left partner it always doubles; as the right one it usually
        // overwrites itself. Growth is ~1.1x per epoch, so a lone founder
        // tends to die out by chance.
        const FOUNDERS: usize = 16;
        const EPOCHS: usize = 100;

        let mut soup = soup_with(CopyOps::Enabled);
        assert_eq!(take_census(&soup, THREADS).replicators, 0);

        (0..FOUNDERS).for_each(|slot| soup.plant(slot, known_replicator()));
        let start = take_census(&soup, THREADS);
        assert_eq!((start.replicators, start.first), (FOUNDERS, Some(0)));

        (0..EPOCHS).for_each(|_| soup.advance());
        let count = take_census(&soup, THREADS).replicators;
        assert!(count > SIZE / 10, "only {count}");
    }

    #[test]
    fn no_copy_ops_no_replicators() {
        const EPOCHS: usize = 200;

        let mut soup = soup_with(CopyOps::Disabled);
        soup.plant(0, known_replicator());
        (0..EPOCHS).for_each(|_| soup.advance());
        assert_eq!(take_census(&soup, THREADS).replicators, 0);
    }
}
