//! BFF interpreter: Brainfuck without I/O, where code and data share one tape.
//!
//!   tape:  [ program A, 64 bytes | program B, 64 bytes ]
//!            ^ ip, head0 and head1 all start at 0
//!
//! The paper does not state the head start or wrapping. Here heads start at 0
//! and wrap around the tape.

pub const PROGRAM_LEN: usize = 64;
pub const TAPE_LEN: usize = 2 * PROGRAM_LEN;

/// Characters read before a run is cut off. No-ops count.
pub const MAX_READS: usize = 1 << 13;

const HEAD0_LEFT: u8 = b'<';
const HEAD0_RIGHT: u8 = b'>';
const HEAD1_LEFT: u8 = b'{';
const HEAD1_RIGHT: u8 = b'}';
const DECREMENT: u8 = b'-';
const INCREMENT: u8 = b'+';
const COPY_0_TO_1: u8 = b'.';
const COPY_1_TO_0: u8 = b',';
const LOOP_OPEN: u8 = b'[';
const LOOP_CLOSE: u8 = b']';

pub type Program = [u8; PROGRAM_LEN];
pub type Tape = [u8; TAPE_LEN];

/// `Disabled` turns `.` and `,` into no-ops: the negative control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyOps {
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Halt {
    TapeEnd,
    ReadLimit,
    UnmatchedBracket,
}

/// Observes copies. `NoTrace` compiles away, so fast runs pay nothing.
pub trait Tracer {
    /// Returns whether the copy changed what the tracer knows.
    fn copied(&mut self, from: usize, to: usize) -> bool;
}

pub struct NoTrace;

impl Tracer for NoTrace {
    fn copied(&mut self, _from: usize, _to: usize) -> bool {
        false
    }
}

/// For each cell, the tape position its byte held before the run.
/// `+` and `-` change a byte's value but not its origin.
#[derive(Clone)]
pub struct OriginTrace {
    origins: [u8; TAPE_LEN],
}

impl OriginTrace {
    pub fn new() -> Self {
        Self {
            origins: std::array::from_fn(|cell| cell as u8),
        }
    }

    pub fn origin(&self, cell: usize) -> usize {
        self.origins[cell] as usize
    }
}

impl Tracer for OriginTrace {
    fn copied(&mut self, from: usize, to: usize) -> bool {
        let origin = self.origins[from];
        let changed = self.origins[to] != origin;
        self.origins[to] = origin;
        changed
    }
}

pub fn join(left: &Program, right: &Program) -> Tape {
    let mut tape = [0; TAPE_LEN];
    tape[..PROGRAM_LEN].copy_from_slice(left);
    tape[PROGRAM_LEN..].copy_from_slice(right);
    tape
}

pub fn split(tape: &Tape) -> (Program, Program) {
    let half = |start: usize| std::array::from_fn(|cell| tape[start + cell]);
    (half(0), half(PROGRAM_LEN))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CycleCheck {
    On,
    #[cfg(test)]
    Off,
}

/// Spots runs that can never change the tape again.
///
/// Few pairs loop endlessly, but they would use most of the CPU time. If the
/// same (ip, head0, head1) returns with no edit in between, the rest of the
/// run repeats it, so stopping early gives the same result.
struct CycleWatch {
    anchor: (usize, usize, usize),
    edited: bool,
    patience: usize,
    jumps_left: usize,
}

impl CycleWatch {
    fn new() -> Self {
        Self {
            anchor: (0, 0, 0),
            edited: true,
            patience: 1,
            jumps_left: 0,
        }
    }

    /// Call on each backward jump: every endless run must make them.
    /// Doubling the patience catches cycles of any length (Brent's method).
    fn is_stuck(&mut self, state: (usize, usize, usize)) -> bool {
        if !self.edited && state == self.anchor {
            return true;
        }

        if self.edited || self.jumps_left == 0 {
            self.patience = if self.edited { 1 } else { 2 * self.patience };
            self.jumps_left = self.patience;
            self.anchor = state;
            self.edited = false;
        }

        self.jumps_left -= 1;
        false
    }
}

pub fn execute<T: Tracer>(tape: &mut Tape, copy_ops: CopyOps, tracer: &mut T) -> Halt {
    interpret(tape, copy_ops, tracer, CycleCheck::On)
}

fn interpret<T: Tracer>(
    tape: &mut Tape,
    copy_ops: CopyOps,
    tracer: &mut T,
    cycle_check: CycleCheck,
) -> Halt {
    let mut watch = CycleWatch::new();
    let mut ip = 0;
    let mut head0 = 0;
    let mut head1 = 0;

    for _ in 0..MAX_READS {
        if ip == TAPE_LEN {
            return Halt::TapeEnd;
        }

        match tape[ip] {
            HEAD0_LEFT => head0 = step_left(head0),
            HEAD0_RIGHT => head0 = step_right(head0),
            HEAD1_LEFT => head1 = step_left(head1),
            HEAD1_RIGHT => head1 = step_right(head1),
            DECREMENT => {
                tape[head0] = tape[head0].wrapping_sub(1);
                watch.edited = true;
            }
            INCREMENT => {
                tape[head0] = tape[head0].wrapping_add(1);
                watch.edited = true;
            }

            COPY_0_TO_1 if copy_ops == CopyOps::Enabled => {
                watch.edited |= tape[head1] != tape[head0];
                watch.edited |= tracer.copied(head0, head1);
                tape[head1] = tape[head0];
            }
            COPY_1_TO_0 if copy_ops == CopyOps::Enabled => {
                watch.edited |= tape[head0] != tape[head1];
                watch.edited |= tracer.copied(head1, head0);
                tape[head0] = tape[head1];
            }

            LOOP_OPEN if tape[head0] == 0 => match find_close(tape, ip) {
                Some(close) => ip = close,
                None => return Halt::UnmatchedBracket,
            },
            LOOP_CLOSE if tape[head0] != 0 => match find_open(tape, ip) {
                Some(open) => {
                    ip = open;
                    if cycle_check == CycleCheck::On && watch.is_stuck((ip, head0, head1)) {
                        return Halt::ReadLimit;
                    }
                }
                None => return Halt::UnmatchedBracket,
            },
            _ => {}
        }

        ip += 1;
    }

    Halt::ReadLimit
}

fn step_left(head: usize) -> usize {
    (head + TAPE_LEN - 1) % TAPE_LEN
}

fn step_right(head: usize) -> usize {
    (head + 1) % TAPE_LEN
}

// Brackets are matched on every jump: the code can rewrite itself mid-run, so
// a cached match could be stale.

fn find_close(tape: &Tape, open: usize) -> Option<usize> {
    let mut depth = 0;

    for cell in open..TAPE_LEN {
        match tape[cell] {
            LOOP_OPEN => depth += 1,
            LOOP_CLOSE => depth -= 1,
            _ => continue,
        }

        if depth == 0 {
            return Some(cell);
        }
    }

    None
}

fn find_open(tape: &Tape, close: usize) -> Option<usize> {
    let mut depth = 0;

    for cell in (0..=close).rev() {
        match tape[cell] {
            LOOP_CLOSE => depth += 1,
            LOOP_OPEN => depth -= 1,
            _ => continue,
        }

        if depth == 0 {
            return Some(cell);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOOP: u8 = b'~';
    const PROBE: usize = 100;

    /// Lays code at the start of a tape of no-ops.
    fn tape_of(code: &[u8]) -> Tape {
        let mut tape = [NOOP; TAPE_LEN];
        tape[..code.len()].copy_from_slice(code);
        tape
    }

    fn run(tape: &mut Tape) -> Halt {
        execute(tape, CopyOps::Enabled, &mut NoTrace)
    }

    #[test]
    fn noops_run_off_the_end() {
        let mut tape = tape_of(b"");
        assert_eq!(run(&mut tape), Halt::TapeEnd);
        assert_eq!(tape, tape_of(b""));
    }

    #[test]
    fn plus_and_minus_edit_head0() {
        let mut tape = tape_of(b">>>>+>--");
        run(&mut tape);
        assert_eq!(tape[4], b'+' + 1);
        assert_eq!(tape[5], b'>' - 2);
    }

    #[test]
    fn arithmetic_wraps() {
        let mut tape = tape_of(b"<-<+");
        tape[TAPE_LEN - 1] = 0;
        tape[TAPE_LEN - 2] = u8::MAX;
        run(&mut tape);
        assert_eq!(tape[TAPE_LEN - 1], u8::MAX);
        assert_eq!(tape[TAPE_LEN - 2], 0);
    }

    #[test]
    fn heads_wrap_both_ways() {
        assert_eq!(step_left(0), TAPE_LEN - 1);
        assert_eq!(step_right(TAPE_LEN - 1), 0);
    }

    #[test]
    fn dot_copies_head0_to_head1() {
        let mut tape = tape_of(b"{.");
        run(&mut tape);
        assert_eq!(tape[TAPE_LEN - 1], b'{');
    }

    #[test]
    fn comma_copies_head1_to_head0() {
        let mut tape = tape_of(b"<},");
        run(&mut tape);
        assert_eq!(tape[TAPE_LEN - 1], b'}');
    }

    #[test]
    fn disabled_copies_do_nothing() {
        let mut tape = tape_of(b"{.<,");
        execute(&mut tape, CopyOps::Disabled, &mut NoTrace);
        assert_eq!(tape, tape_of(b"{.<,"));
    }

    #[test]
    fn open_skips_nested_loop_on_zero() {
        // head0 sits on a zero, so both increments inside are skipped.
        let mut tape = tape_of(b"<[+[+]+]");
        tape[TAPE_LEN - 1] = 0;
        assert_eq!(run(&mut tape), Halt::TapeEnd);
        assert_eq!(tape[TAPE_LEN - 1], 0);
    }

    #[test]
    fn close_loops_until_zero() {
        let mut tape = tape_of(b"<[-]");
        tape[TAPE_LEN - 1] = 9;
        assert_eq!(run(&mut tape), Halt::TapeEnd);
        assert_eq!(tape[TAPE_LEN - 1], 0);
    }

    #[test]
    fn unmatched_brackets_halt() {
        let mut close = tape_of(b"]");
        assert_eq!(run(&mut close), Halt::UnmatchedBracket);

        let mut open = tape_of(b"<[");
        open[TAPE_LEN - 1] = 0;
        assert_eq!(run(&mut open), Halt::UnmatchedBracket);
    }

    #[test]
    fn endless_loop_hits_read_limit() {
        let mut tape = tape_of(b"[]");
        assert_eq!(run(&mut tape), Halt::ReadLimit);
    }

    #[test]
    fn cycle_check_changes_nothing() {
        use crate::rng::{Rng, Stream};
        const TAPES: usize = 60_000;
        const OPS: &[u8] = b"<>{}-+.,[]";

        let mut rng = Rng::new(11, Stream::Init, 0, 0);
        let mut endless = 0;

        for case in 0..TAPES {
            let mut slow: Tape = rng.bytes();

            // Raw noise, then tapes with a quarter or half real instructions.
            for cell in 0..TAPE_LEN {
                if rng.below(4) < case % 3 {
                    slow[cell] = OPS[rng.below(OPS.len())];
                }
            }

            let mut fast = slow;
            let mut slow_trace = OriginTrace::new();
            let mut fast_trace = OriginTrace::new();
            let mut plain = slow;

            let slow_halt = interpret(&mut slow, CopyOps::Enabled, &mut slow_trace, CycleCheck::Off);
            let fast_halt = execute(&mut fast, CopyOps::Enabled, &mut fast_trace);
            let plain_halt = run(&mut plain);

            assert_eq!((slow_halt, slow), (fast_halt, fast), "case {case}");
            assert_eq!((slow_halt, slow), (plain_halt, plain), "case {case}");
            assert_eq!(slow_trace.origins, fast_trace.origins, "case {case}");
            endless += usize::from(slow_halt == Halt::ReadLimit);
        }

        assert!(endless > TAPES / 100, "too few endless cases: {endless}");
    }

    #[test]
    fn trace_follows_copies_not_edits() {
        let mut tape = tape_of(b"{.+");
        let mut trace = OriginTrace::new();
        execute(&mut tape, CopyOps::Enabled, &mut trace);
        assert_eq!(trace.origin(TAPE_LEN - 1), 0);
        assert_eq!(trace.origin(0), 0);
        assert_eq!(trace.origin(PROBE), PROBE);
    }

    #[test]
    fn split_undoes_join() {
        let left = [1; PROGRAM_LEN];
        let right = [2; PROGRAM_LEN];
        assert_eq!(split(&join(&left, &right)), (left, right));
    }

    /// Writes cases for analysis/check_vm.js, which tests the JavaScript copy.
    #[test]
    #[ignore = "writes a file; run it before analysis/check_vm.js"]
    fn write_vm_cases() {
        use crate::rng::{Rng, Stream};
        const CASES: usize = 6_000;
        const OPS: &[u8] = b"<>{}-+.,[]";
        const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/vm_cases.jsonl");

        let mut rng = Rng::new(77, Stream::Init, 0, 0);
        let mut lines = String::new();

        for case in 0..CASES {
            let mut tape: Tape = rng.bytes();
            for cell in 0..TAPE_LEN {
                if rng.below(4) < case % 3 {
                    tape[cell] = OPS[rng.below(OPS.len())];
                }
            }

            let input = tape;
            let mut trace = OriginTrace::new();
            let halt = execute(&mut tape, CopyOps::Enabled, &mut trace);
            let origins = trace.origins;

            lines += &format!(
                "{{\"input\":{input:?},\"tape\":{tape:?},\"origins\":{origins:?},\"halt\":\"{halt:?}\"}}\n"
            );
        }

        std::fs::write(PATH, lines).unwrap();
    }
}
