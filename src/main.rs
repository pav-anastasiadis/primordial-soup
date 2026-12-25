//! Runs a soup and logs it until replicators take over or time runs out.

mod ancestry;
mod census;
mod checkpoint;
mod metrics;
mod options;
mod rng;
mod soup;
mod vm;

use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use ancestry::{write_ancestry, Limit};
use census::{known_replicator, take_census};
use options::{AfterTakeover, Options, Task};
use soup::{Rules, Soup};
use vm::Program;

/// Epochs between log rows.
const LOG_EVERY: u64 = 32;
const CHECKPOINT_EVERY: u64 = 1024;

/// Replicators in more than 1 of this many slots count as a takeover.
const TAKEOVER_DIVISOR: usize = 10;

const ANCESTRY_FILE: &str = "ancestry.jsonl";
const LOG_FILE: &str = "log.csv";
const CHECKPOINT_FILE: &str = "latest.soup";
const LOG_HEADER: &str = "epoch,entropy,high_order,distinct,top_count,replicators";

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n\n{}", options::USAGE);
            return ExitCode::FAILURE;
        }
    };

    let result = match options.task {
        Task::Search => run(&options),
        Task::Trace => trace(&options),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let dir = options.out.join(format!("seed-{}", options.seed));
    fs::create_dir_all(&dir)?;

    let mut soup = open_soup(options, &dir)?;
    let mut log = open_log(&dir, soup.epoch())?;
    let start = Instant::now();
    let start_epoch = soup.epoch();
    let mut seen_replicator = false;

    while soup.epoch() < options.epochs {
        soup.advance();

        if soup.epoch() % CHECKPOINT_EVERY == 0 {
            checkpoint::save(&soup, &dir.join(CHECKPOINT_FILE))?;
        }

        if soup.epoch() % LOG_EVERY != 0 {
            continue;
        }

        let census = take_census(&soup, options.threads);
        log_row(&mut log, &soup, census.len())?;

        if let (false, Some(slot)) = (seen_replicator, census.first()) {
            seen_replicator = true;
            report_first(&soup, *slot, census.len());
        }

        let took_over = census.len() > soup.programs().len() / TAKEOVER_DIVISOR;
        if took_over && options.after_takeover == AfterTakeover::Stop {
            println!("seed {}: takeover at epoch {}", options.seed, soup.epoch());
            break;
        }
    }

    checkpoint::save(&soup, &dir.join(CHECKPOINT_FILE))?;

    let seconds = start.elapsed().as_secs_f64();
    println!(
        "seed {}: stopped at epoch {} after {seconds:.1} s ({:.1} epochs/s), digest {:016x}",
        options.seed,
        soup.epoch(),
        (soup.epoch() - start_epoch) as f64 / seconds,
        soup.digest(),
    );

    Ok(())
}

fn trace(options: &Options) -> Result<(), Box<dyn Error>> {
    let dir = options.out.join(format!("seed-{}", options.seed));
    fs::create_dir_all(&dir)?;
    let path = dir.join(ANCESTRY_FILE);

    let limits = [
        Limit::Epochs(options.epochs),
        Limit::Replicators(options.programs / TAKEOVER_DIVISOR),
    ];
    let soup = write_ancestry(
        fresh_soup(options),
        options.threads,
        options.records,
        &limits,
        &path,
    )?;

    println!(
        "seed {}: traced to epoch {}, digest {:016x}, wrote {}",
        options.seed,
        soup.epoch(),
        soup.digest(),
        path.display(),
    );
    Ok(())
}

/// Continues from the checkpoint in `dir` if there is one.
fn open_soup(options: &Options, dir: &Path) -> Result<Soup, Box<dyn Error>> {
    let rules = rules(options);
    let saved = dir.join(CHECKPOINT_FILE);

    if saved.exists() {
        let soup = checkpoint::load(&saved, options.threads)?;
        if soup.rules() != rules || soup.programs().len() != options.programs {
            return Err(format!("{} has other settings", saved.display()).into());
        }

        println!("seed {}: resuming at epoch {}", options.seed, soup.epoch());
        return Ok(soup);
    }

    Ok(fresh_soup(options))
}

fn fresh_soup(options: &Options) -> Soup {
    let mut soup = Soup::random(rules(options), options.programs, options.threads);
    (0..options.plant).for_each(|slot| soup.plant(slot, known_replicator()));
    soup
}

fn rules(options: &Options) -> Rules {
    Rules {
        seed: options.seed,
        mutation_rate: options.mutation_rate,
        copy_ops: options.copy_ops,
    }
}

/// Opens the log, dropping rows past `epoch`: a crashed run may have logged
/// further than its last checkpoint.
fn open_log(dir: &Path, epoch: u64) -> Result<File, Box<dyn Error>> {
    let path = dir.join(LOG_FILE);
    let old = fs::read_to_string(&path).unwrap_or_default();

    let mut kept = format!("{LOG_HEADER}\n");
    for row in old.lines().skip(1) {
        let row_epoch = row.split(',').next().and_then(|cell| cell.parse().ok());
        if row_epoch.is_some_and(|logged: u64| logged <= epoch) {
            kept += row;
            kept.push('\n');
        }
    }

    fs::write(&path, kept)?;
    Ok(OpenOptions::new().append(true).open(path)?)
}

fn log_row(log: &mut File, soup: &Soup, replicators: usize) -> std::io::Result<()> {
    let metrics = metrics::measure(soup.programs());
    writeln!(
        log,
        "{},{:.4},{:.4},{},{},{replicators}",
        soup.epoch(),
        metrics.entropy,
        metrics.high_order,
        metrics.distinct,
        metrics.top_count,
    )
}

fn report_first(soup: &Soup, slot: usize, count: usize) {
    println!(
        "seed {}: first replicators seen at epoch {} ({count} of them), slot {slot}:\n  {}",
        soup.rules().seed,
        soup.epoch(),
        printable(&soup.programs()[slot]),
    );
}

/// Shows instructions as themselves and every other byte as a blank or dot.
fn printable(program: &Program) -> String {
    program
        .iter()
        .map(|&byte| match byte {
            0 => '0',
            _ if b"<>{}-+.,[]".contains(&byte) => byte as char,
            _ => ' ',
        })
        .collect()
}
