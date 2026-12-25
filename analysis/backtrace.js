// Walks one program back through the meetings that made it. Needs whole soups
// for consecutive epochs:
//   PROGRAMS=131072 SEED=4 OUT=runs/seed-4-full analysis/snapshots.sh $(seq 4270 4301)
//   node analysis/backtrace.js seed-4-full 4 4301 25890
const { PROGRAM_LEN, meet, halves, printable } = require('./common.js');
const { label } = require('./behaviour.js');
const soups = require('./snapshot.js');

const NAMES = ['not a copier', 'stopped by zeros', 'not stopped'];
const MASK = (1n << 64n) - 1n;
const GOLDEN_GAMMA = 0x9e3779b97f4a7c15n;
const SHUFFLE_STREAM = 2n;

/// SplitMix64, as in src/rng.rs.
function mix(value) {
  let z = value;
  z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & MASK;
  z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & MASK;
  return z ^ (z >> 31n);
}

/// The pairing of an epoch, as in Soup::shuffle.
function pairing(seed, epoch, size) {
  let state = mix(BigInt(seed));
  for (const part of [SHUFFLE_STREAM, BigInt(epoch), 0n]) {
    state = mix(((state + GOLDEN_GAMMA) & MASK) ^ part);
  }

  const order = Array.from({ length: size }, (_, slot) => slot);
  for (let last = size - 1; last > 0; last--) {
    state = (state + GOLDEN_GAMMA) & MASK;
    const other = Number((mix(state) * BigInt(last + 1)) >> 64n);
    [order[last], order[other]] = [order[other], order[last]];
  }

  return order;
}

const [name, seed, lastEpoch, startSlot] = process.argv.slice(2);
const soup = soups.open(name);
const saved = new Set(soup.epochs());

let slot = Number(startSlot);
let program = soup.programs(Number(lastEpoch))[slot];
console.log(`${lastEpoch} slot ${slot}  ${printable(program)}  ${NAMES[label(program)]}`);

for (let epoch = Number(lastEpoch) - 1; saved.has(epoch); epoch--) {
  const before = soup.programs(epoch);
  const order = pairing(seed, epoch, before.length);
  const at = order.indexOf(slot);
  const pair = [order[at - (at % 2)], order[at - (at % 2) + 1]];

  const state = meet(before[pair[0]], before[pair[1]]);
  const half = at % 2;
  const made = halves(state)[half];
  const mutated = made.filter((byte, cell) => byte !== program[cell]).length;
  const origins = state.o.slice(half * PROGRAM_LEN, (half + 1) * PROGRAM_LEN);
  const fromRight = origins.filter((origin) => origin >= PROGRAM_LEN).length;

  console.log(`\nmeeting in epoch ${epoch}: ${pair}, ${fromRight} of 64 bytes from the right, ${mutated} mutated`);
  pair.forEach((member, side) => {
    const text = `${printable(before[member])}  ${NAMES[label(before[member])]}`;
    console.log(`  ${side ? 'right' : 'left '} ${String(member).padStart(6)}  ${text}`);
  });

  if (origins.some((origin, cell) => origin !== half * PROGRAM_LEN + cell)) {
    console.log(`  origins ${origins.join(' ')}`);
  }

  slot = fromRight > PROGRAM_LEN / 2 ? pair[1] : pair[0];
  program = before[slot];
}
