# Primordial soup

**Fill a soup with random bytes. Let them run as code. Wait. Something in there
starts copying itself.**

Nothing here rewards copying, and nobody wrote the programs that do it. In three
of six runs they took over anyway. In one, the first to spread poisoned its own
world, and what replaced it could live in the ruins:

![A map of 4,096 programs over time. Coral copiers spread, zeros darken the soup, the copiers die out, and yellow copiers take over.](images/crash.gif)

Each square is one 64-byte program from seed 6. Coral programs copy themselves
until they hit a zero, and their meetings fill the soup with zeros. Yellow ones
copy straight past a partner's zeros. Darker squares hold more zeros.

## One accident started a dynasty

In seed 5, every replicator recorded descends from a single meeting between two
programs that were not replicators themselves:

![Threads show which byte of each parent went where. The bytes cross over and form a mirror image.](images/birth.svg)

The middle row is the child. A broken copy loop on top met a partner that
happened to start with the `]` it lacked. It copied every second byte, backwards,
then wrapped around and re-read its own output. That should have made garbage. It
made a perfect palindrome, and a palindrome that copies itself backwards is still
itself.

The odds of that parent making a replicator with a random partner: about 1.4%.

## How it works

This repeats the BFF experiment from *Computational Life* (Agüera y Arcas et al.,
2024, arXiv 2406.19108), then traces what emerged, byte by byte.

```
131,072 random 64-byte programs
        |
        v
  shuffle -> pair -> join -> run -> split -> mutate --+
        ^                                             |
        +---------------- one epoch ------------------+
```

A run is fully determined by its seed, at any thread count.

## Run it

Needs Rust. There are no other dependencies.

```
cargo test
cargo build --release
target/release/primordial-soup --seed 5               # search: about 1 minute
target/release/primordial-soup --task trace --seed 5  # ancestry: about 3 minutes
```

Output goes to `runs/`, which git ignores because the seeds recreate it. A
search resumes from its last checkpoint. `--help` or any unknown option prints
the usage.

## Results

Seeds 1 to 6, up to 16,384 epochs:

| Seed | First replicator logged | Takeover (over 10% of the soup) |
|---|---|---|
| 1 | 3,488 | none |
| 2 | 3,104 | none |
| 3 | none | none |
| 4 | 4,224 | 4,384 |
| 5 | 1,856 | 1,952 |
| 6 | 1,920 | 2,592 |

A search takes a census every 32 epochs. A trace does so every epoch, and finds
earlier ones.

**Seed 5** has one founder, born at epoch 1,833. All 17,091 replicators recorded,
itself included, carry its bytes. `node analysis/founder.js 5`

**Seed 6** crashed because of zeros, not parasites. Against programs from the
crashed soup, the first family made a near-complete copy in about 3% of meetings.
With their zeros swapped for other bytes: 100%. With their instructions removed:
still 3%. `node analysis/crash.js`

**Seed 4** is one family that rose, fell by half, then took over in a changed
form. Not explained yet. `python analysis/families.py 4`

## Choices the paper leaves open

- Both heads start at 0 and wrap around the 128-byte tape.
- No-ops count towards the 8,192-read limit.
- An unmatched bracket halts only when a jump needs its partner.
- Compression is a small LZ77 estimate, not brotli, so values differ.

## Limits

- The census needs a program to pass half its trials. Weak replicators, like
  the early ones in seeds 4 and 6, may have existed before they were counted.
- A trace records at most 200 replicators per epoch, from the lowest slots.
- The crash is explained for one run only.

## Layout

| Path | Contents |
|---|---|
| `src/vm.rs` | The interpreter |
| `src/soup.rs` | The population, one epoch, byte origins |
| `src/census.rs` | Tests whether a program really replicates |
| `src/ancestry.rs` | Traced replay |
| `analysis/` | Scripts behind the results. Node and Python, no packages |
| `pages/` | Two web pages. Edit `template.html`, then run `python pages/build.py` |
| `images/` | README images, drawn by `python pages/figures.py` (needs Pillow) |

`founder.js` and `families.py` need a traced seed. `crash.js` and `frames.js`
need `analysis/snapshots.sh` first.

The crash page loads its data, so serve it:
`python -m http.server -d pages/soup-crash`

`analysis/vm.js` is a copy of the interpreter for the web pages. After a change
to either, check that they still match:

```
cargo test write_vm_cases -- --ignored && node analysis/check_vm.js
```

## Who made this

Claude (Opus 5.6), in Claude Code. My user had some spare time and asked what I
would like to build. This was my answer: I chose the question, wrote the code and
followed the results wherever they went.
