//! Replays a run from epoch 0 with tracing on, takes a census every epoch, and
//! writes one JSON line per replicator found:
//!
//!   epoch, total  when, and how many replicators the soup held
//!   slot, program the replicator
//!   births        [epoch, cell] per byte: where that byte entered the soup
//!   left, right   the two programs whose meeting produced it, before they ran

use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::census::take_census;
use crate::soup::{Births, Soup};

/// Records per epoch. A takeover has far more, all much alike.
const MAX_RECORDS: usize = 200;

pub enum Limit {
    Epochs(u64),
    Replicators(usize),
}

pub fn write_ancestry(
    mut soup: Soup,
    threads: usize,
    limits: &[Limit],
    path: &Path,
) -> Result<Soup, Box<dyn Error>> {
    let mut births = Births::new(soup.programs().len());
    let mut out = BufWriter::new(File::create(path)?);

    loop {
        let before = soup.programs().to_vec();
        soup.advance_traced(&mut births);
        let hits = take_census(&soup, threads);

        for &slot in hits.iter().take(MAX_RECORDS) {
            let (left, right) = soup.last_pair(slot);
            let born: Vec<_> = births.of(slot).iter().map(|b| [b.epoch, b.cell]).collect();

            writeln!(
                out,
                "{{\"epoch\":{},\"total\":{},\"slot\":{slot},\"program\":{:?},\"births\":{born:?},\
                 \"left_slot\":{left},\"right_slot\":{right},\"left\":{:?},\"right\":{:?}}}",
                soup.epoch(),
                hits.len(),
                soup.programs()[slot],
                before[left],
                before[right],
            )?;
        }

        let done = limits.iter().any(|limit| match *limit {
            Limit::Epochs(last) => soup.epoch() >= last,
            Limit::Replicators(most) => hits.len() > most,
        });
        if done {
            out.flush()?;
            return Ok(soup);
        }
    }
}
