//! Saves and restores soups.
//!
//!   magic | seed | epoch | mutation rate | copy ops | size | programs
//!   Each header field after the magic is a little-endian u64.

use std::fs;
use std::io::{self, Error, ErrorKind};
use std::path::Path;

use crate::soup::{Rules, Soup};
use crate::vm::{CopyOps, Program, PROGRAM_LEN};

const MAGIC: &[u8; 8] = b"BFFSOUP1";
const FIELD_LEN: usize = 8;
const FIELD_COUNT: usize = 5;
const HEADER_LEN: usize = MAGIC.len() + FIELD_COUNT * FIELD_LEN;

const COPY_ENABLED: u64 = 1;
const COPY_DISABLED: u64 = 0;

pub fn save(soup: &Soup, path: &Path) -> io::Result<()> {
    let rules = soup.rules();
    let copy_ops = match rules.copy_ops {
        CopyOps::Enabled => COPY_ENABLED,
        CopyOps::Disabled => COPY_DISABLED,
    };
    let fields: [u64; FIELD_COUNT] = [
        rules.seed,
        soup.epoch(),
        rules.mutation_rate.to_bits(),
        copy_ops,
        soup.programs().len() as u64,
    ];

    let mut data = MAGIC.to_vec();
    fields
        .iter()
        .for_each(|field| data.extend(field.to_le_bytes()));
    data.extend(soup.programs().as_flattened());

    // Rename last, so a crash mid-write cannot damage the previous checkpoint.
    let partial = path.with_extension("partial");
    fs::write(&partial, data)?;
    fs::rename(partial, path)
}

pub fn load(path: &Path, threads: usize) -> io::Result<Soup> {
    let data = fs::read(path)?;
    if data.len() < HEADER_LEN || !data.starts_with(MAGIC) {
        return Err(corrupt("not a soup checkpoint"));
    }

    let (header, body) = data.split_at(HEADER_LEN);
    let field = |index: usize| {
        let start = MAGIC.len() + index * FIELD_LEN;
        let mut raw = [0; FIELD_LEN];
        raw.copy_from_slice(&header[start..start + FIELD_LEN]);
        u64::from_le_bytes(raw)
    };

    if body.len() as u64 != field(4).saturating_mul(PROGRAM_LEN as u64) {
        return Err(corrupt("checkpoint is truncated"));
    }

    let copy_ops = match field(3) {
        COPY_ENABLED => CopyOps::Enabled,
        COPY_DISABLED => CopyOps::Disabled,
        _ => return Err(corrupt("unknown copy-ops value")),
    };
    let rules = Rules {
        seed: field(0),
        mutation_rate: f64::from_bits(field(2)),
        copy_ops,
    };
    let programs: Vec<Program> = body
        .chunks_exact(PROGRAM_LEN)
        .map(|chunk| std::array::from_fn(|cell| chunk[cell]))
        .collect();

    Ok(Soup::restore(rules, field(1), programs, threads))
}

fn corrupt(reason: &str) -> Error {
    Error::new(ErrorKind::InvalidData, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREADS: usize = 2;

    fn temp_file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("soup-{}-{name}", std::process::id()))
    }

    #[test]
    fn round_trip_keeps_everything() {
        let rules = Rules {
            seed: 9,
            mutation_rate: 0.001,
            copy_ops: CopyOps::Disabled,
        };
        let mut soup = Soup::random(rules, 256, THREADS);
        (0..5).for_each(|_| soup.advance());

        let path = temp_file("round-trip");
        save(&soup, &path).unwrap();
        let mut loaded = load(&path, THREADS).unwrap();
        fs::remove_file(&path).unwrap();

        assert_eq!((loaded.rules(), loaded.epoch()), (rules, 5));
        soup.advance();
        loaded.advance();
        assert_eq!(loaded.digest(), soup.digest());
    }

    #[test]
    fn rejects_foreign_files() {
        let path = temp_file("foreign");
        fs::write(&path, b"not a soup").unwrap();
        let result = load(&path, THREADS);
        fs::remove_file(&path).unwrap();
        assert!(result.is_err());
    }
}
