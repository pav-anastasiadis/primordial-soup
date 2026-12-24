// Why did seed 6's first family crash?
//
// 1. Runs each known program against real soup members: as they were, with
//    zeros swapped for other bytes, and with instructions removed.
// 2. Counts which meetings add zeros to the soup.
//
//   analysis/snapshots.sh && node analysis/crash.js
const { NOOP, isOp, makeRandom, meet, halves, bytesCopied } = require('./common.js');
const snapshot = require('./snapshot.js');
const known = require('./programs.json');

const PARTNERS = 600;
const NEARLY_ALL = 58; // 90% of 64 bytes
const TEST_EPOCHS = [1900, 1940, 1960, 1980, 2000, 2100, 2300, 2500, 2560, 2584];
const MEETINGS = 30000;
const ZERO_EPOCHS = [1940, 1960];

// The loop [ , > } < < ] with any no-ops in between.
const EARLY_LOOP = /\[[^\[\]]*,[^\[\]]*>[^\[\]]*\}[^\[\]]*<[^\[\]]*<[^\[\]]*\]/;

const random = makeRandom(6);
const pick = (list) => list[Math.floor(random() * list.length)];
const zeros = (program) => program.filter((byte) => byte === 0).length;

const swapZeros = (program) => program.map((byte) => byte || 1 + Math.floor(random() * 255));
const removeOps = (program) => program.map((byte) => (isOp(byte) ? NOOP : byte));

function copyRate(program, partners) {
  const copies = partners.filter((partner) => bytesCopied(meet(program, partner)) >= NEARLY_ALL);
  return Math.round((100 * copies.length) / partners.length);
}

console.log('% of meetings with a near-complete copy: as they were / zeros swapped / no instructions');
for (const epoch of TEST_EPOCHS) {
  const soup = snapshot.programs(epoch);
  const partners = Array.from({ length: PARTNERS }, () => pick(soup));
  const variants = [partners, partners.map(swapZeros), partners.map(removeOps)];

  const cells = Object.entries(known).map(
    ([name, program]) => `${name} ${variants.map((variant) => copyRate(program, variant)).join('/')}`,
  );
  console.log(epoch, cells.join('  '));
}

console.log('\nnew zeros by who leads the meeting');
for (const epoch of ZERO_EPOCHS) {
  const soup = snapshot.programs(epoch);
  const added = { early: 0, other: 0 };

  for (let meeting = 0; meeting < MEETINGS; meeting++) {
    const [left, right] = [pick(soup), pick(soup)];
    const leader = EARLY_LOOP.test(String.fromCharCode(...left)) ? 'early' : 'other';
    const after = halves(meet(left, right));
    added[leader] += zeros(after[0]) + zeros(after[1]) - zeros(left) - zeros(right);
  }

  console.log(epoch, added);
}
