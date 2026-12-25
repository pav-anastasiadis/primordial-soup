# Primordial soup

**Fill a soup with random bytes. Let them run as code. Wait. Something in there
starts copying itself.**

Nothing here rewards copying, and nobody wrote the programs that do it. In three
of six runs they took over anyway. In one, the first to spread poisoned its own
world, and what replaced it could live in the ruins. In another, the poison itself
produced the cure.

![A map of 4,096 programs over time. Coral copiers spread, zeros darken the soup, the copiers die out, and yellow copiers take over.](images/crash.gif)

Each square is one 64-byte program from seed 6. Coral programs copy themselves
until they hit a zero, and their meetings fill the soup with zeros. Yellow ones
copy straight past a partner's zeros. Darker squares hold more zeros.

## New to this? Start here

How a strip of bytes copies itself, one step at a time (5 minutes):

https://github.com/user-attachments/assets/a3820f02-b6fb-43e1-88a4-ea6fbf54c4eb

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

## The poison made the cure

Seed 4's family had the same weakness as seed 6's, and poisoned its soup the same
way: meetings its loop led made over 90% of the new zeros. As zeros rose from 0.5% to 9.5% of all bytes, its rate of near-complete
copies fell from 88% to 5%. This time nothing replaced it. It changed:

```
before  ·<[··,·········<··}······]]······}··<·········,··[·····0··<·,·0·
after   ·<[··,··,······<··}·,····]]······}············,·<[·····0··<·}·0·
                            ^ copies the byte before the loop checks it
```

That happened in one meeting, in epoch 4,299. No byte mutated, and none came from
the partner. The partner ended in a zero, which stopped the copy loop almost at
once. The program's own code ran on and copied 15 of its own bytes over itself.
One was a comma, and it landed where zeros could no longer stop the loop.

Replay the meeting with that zero swapped, and the program is ruined. Swap all the
partner's zeros, and it stays its old, vulnerable self. It needed the poison.

The new form is not a palindrome. Its child is its mirror image, its grandchild is
the first form again, and both can copy themselves. It cleaned the soup, from 9.5%
zeros to 0.9%, and by epoch 4,400 zero-proof copiers filled 63% of it. Then copiers that
zeros *can* stop came back, from 3% to 12% of the soup, and zeros rose again.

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

**Seed 4** poisoned itself too, then evolved past it. `node analysis/rewrite.js`
replays the turning point, `adaptation.js` the rise and fall, and `inherited.js`
who carries the change.

## Choices the paper leaves open

- Both heads start at 0 and wrap around the 128-byte tape.
- No-ops count towards the 8,192-read limit.
- An unmatched bracket halts only when a jump needs its partner.
- Compression is a small LZ77 estimate, not brotli, so values differ.

## Limits

- The census needs a program to pass half its trials. Weak replicators, like
  the early ones in seeds 4 and 6, may have existed before they were counted.
- A trace records at most 200 replicators per epoch, from the lowest slots.
- Two crashes are explained, in seeds 4 and 6. Seed 5 was stopped at its takeover.
- In seed 4, 104 of 171 zero-proof copiers sampled at the takeover carry the exact
  rearrangement. The rest may have changed further, or arisen separately.
- Whether the copiers that came back in seed 4 are the old family is not known.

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
need `analysis/snapshots.sh` first, and
`adaptation.js` needs it for seed 4, as its first lines show. `inherited.js` needs
a traced seed 4. `rewrite.js` needs nothing.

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
