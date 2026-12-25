//! Command line.

use std::path::PathBuf;
use std::str::FromStr;

use crate::vm::CopyOps;

pub const USAGE: &str = "\
Usage: primordial-soup [options]

  --seed N                       random seed (1)
  --epochs N                     last epoch to run to (16384)
  --programs N                   soup size, even (131072)
  --mutation RATE                chance per byte per epoch (0.00024)
  --threads N                    worker threads (4)
  --plant N                      hand-written replicators to add (0)
  --copy-ops enabled|disabled    disabled is the negative control (enabled)
  --after-takeover stop|continue (stop)
  --task search|trace            trace replays from epoch 0 and records the
                                 ancestry of every replicator (search)
  --records N                    replicators to record per epoch when tracing;
                                 a takeover has many, much alike (200)
  --out DIR                      output folder (runs)";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AfterTakeover {
    Stop,
    Continue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Search,
    Trace,
}

#[derive(Debug)]
pub struct Options {
    pub seed: u64,
    pub epochs: u64,
    pub programs: usize,
    pub mutation_rate: f64,
    pub threads: usize,
    pub plant: usize,
    pub copy_ops: CopyOps,
    pub after_takeover: AfterTakeover,
    pub task: Task,
    pub records: usize,
    pub out: PathBuf,
}

impl Default for Options {
    /// Size, epochs and mutation rate follow the paper.
    fn default() -> Self {
        Self {
            seed: 1,
            epochs: 1 << 14,
            programs: 1 << 17,
            mutation_rate: 0.000_24,
            threads: 4,
            plant: 0,
            copy_ops: CopyOps::Enabled,
            after_takeover: AfterTakeover::Stop,
            task: Task::Search,
            records: 200,
            out: PathBuf::from("runs"),
        }
    }
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();

        while let Some(flag) = args.next() {
            let value = args.next().ok_or(format!("{flag} needs a value"))?;

            match flag.as_str() {
                "--seed" => options.seed = number(&flag, &value)?,
                "--epochs" => options.epochs = number(&flag, &value)?,
                "--programs" => options.programs = number(&flag, &value)?,
                "--mutation" => options.mutation_rate = number(&flag, &value)?,
                "--threads" => options.threads = number(&flag, &value)?,
                "--plant" => options.plant = number(&flag, &value)?,
                "--records" => options.records = number(&flag, &value)?,
                "--out" => options.out = PathBuf::from(value),

                "--copy-ops" => {
                    options.copy_ops = match value.as_str() {
                        "enabled" => CopyOps::Enabled,
                        "disabled" => CopyOps::Disabled,
                        _ => return Err(format!("bad {flag}: {value}")),
                    }
                }
                "--after-takeover" => {
                    options.after_takeover = match value.as_str() {
                        "stop" => AfterTakeover::Stop,
                        "continue" => AfterTakeover::Continue,
                        _ => return Err(format!("bad {flag}: {value}")),
                    }
                }

                "--task" => {
                    options.task = match value.as_str() {
                        "search" => Task::Search,
                        "trace" => Task::Trace,
                        _ => return Err(format!("bad {flag}: {value}")),
                    }
                }

                _ => return Err(format!("unknown option {flag}")),
            }
        }

        options.check()
    }

    fn check(self) -> Result<Self, String> {
        if self.programs == 0 || self.programs % 2 != 0 {
            return Err("--programs must be even and above 0".into());
        }
        if self.threads == 0 {
            return Err("--threads must be above 0".into());
        }
        if !(0.0..1.0).contains(&self.mutation_rate) {
            return Err("--mutation must be in [0, 1)".into());
        }
        if self.plant > self.programs {
            return Err("--plant exceeds --programs".into());
        }

        Ok(self)
    }
}

fn number<T: FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad {flag}: {value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options, String> {
        Options::parse(line.split_whitespace().map(String::from))
    }

    #[test]
    fn reads_flags() {
        let options = parse("--seed 5 --copy-ops disabled --after-takeover continue").unwrap();
        assert_eq!(options.seed, 5);
        assert_eq!(options.copy_ops, CopyOps::Disabled);
        assert_eq!(options.after_takeover, AfterTakeover::Continue);
    }

    #[test]
    fn rejects_bad_input() {
        for line in ["--seed", "--seed x", "--what 1", "--programs 3", "--threads 0", "--mutation 1"] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
