// Shared by the analysis scripts.
const { fresh, step } = require('./vm.js');

const PROGRAM_LEN = 64;
const GENERATIONS = 4;
const MIN_INHERITED = 16;
const TRIALS = 16;
const MIN_SURVIVALS = 8;

const NOOP = 126; // ~
const FILLER = 124; // |
const OPS = '<>{}-+.,[]';

const isOp = (byte) => OPS.includes(String.fromCharCode(byte));

/// Seeded, so every script prints the same numbers each time (mulberry32).
function makeRandom(seed) {
  let state = seed;

  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

const randomProgram = (random) =>
  Array.from({ length: PROGRAM_LEN }, () => Math.floor(random() * 256));

function meet(left, right) {
  const state = fresh([...left, ...right]);
  while (!state.halt) {
    step(state);
  }

  return state;
}

const halves = (state) => [
  [...state.t.slice(0, PROGRAM_LEN)],
  [...state.t.slice(PROGRAM_LEN)],
];

/// How many distinct bytes of the left program ended up on the right.
const bytesCopied = (state) =>
  new Set(state.o.slice(PROGRAM_LEN).filter((origin) => origin < PROGRAM_LEN)).size;

/// Same rule as src/census.rs: does the lineage keep copying?
function lineageSurvives(founder, nextPartner, generations = GENERATIONS) {
  let parent = founder;
  let ancestry = founder.map((_, cell) => cell);

  for (let generation = 0; generation < generations; generation++) {
    const state = meet(parent, nextPartner());
    ancestry = state.o
      .slice(PROGRAM_LEN)
      .map((origin) => (origin < PROGRAM_LEN ? ancestry[origin] : -1));

    if (new Set(ancestry.filter((cell) => cell >= 0)).size < MIN_INHERITED) {
      return false;
    }

    parent = halves(state)[1];
  }

  return true;
}

function isReplicator(program, random) {
  const survives = () => lineageSurvives(program, () => randomProgram(random));
  if (!survives()) {
    return false;
  }

  let survivals = 1;
  for (let trial = 1; trial < TRIALS; trial++) {
    survivals += survives();
  }

  return survivals >= MIN_SURVIVALS;
}

const countZeros = (program) => program.filter((byte) => byte === 0).length;

/// Net zeros added by random meetings, split by whether `loop` leads them.
function newZeros(soup, loop, meetings, random) {
  const pick = () => soup[Math.floor(random() * soup.length)];
  const added = { family: 0, other: 0 };

  for (let meeting = 0; meeting < meetings; meeting++) {
    const [left, right] = [pick(), pick()];
    const leader = loop.test(String.fromCharCode(...left)) ? 'family' : 'other';
    const after = halves(meet(left, right));
    const before = countZeros(left) + countZeros(right);
    added[leader] += countZeros(after[0]) + countZeros(after[1]) - before;
  }

  return added;
}

/// Instructions as themselves, zero as 0, everything else as a dot.
const printable = (program) =>
  [...program]
    .map((byte) => (byte === 0 ? '0' : isOp(byte) ? String.fromCharCode(byte) : '·'))
    .join('');

module.exports = {
  PROGRAM_LEN, NOOP, FILLER, isOp, makeRandom, randomProgram, meet, halves,
  bytesCopied, lineageSurvives, isReplicator, printable,
  newZeros,
};
