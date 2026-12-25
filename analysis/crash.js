// Why did seed 6's first family crash?
//
// 1. Runs each known program against real soup members: as they were, with
//    zeros swapped for other bytes, and with instructions removed.
// 2. Counts which meetings add zeros to the soup.
//
//   analysis/snapshots.sh && node analysis/crash.js
const { NOOP, isOp, makeRandom, meet, bytesCopied, newZeros } = require('./common.js');
const soups = require('./snapshot.js').open('crash');
const { early, late, seed5, first1324 } = require('./programs.json');

const known = { early, late, seed5, first1324 };

const PARTNERS = 600;
const NEARLY_ALL = 58; // 90% of 64 bytes
const TEST_EPOCHS = [1900, 1940, 1960, 1980, 2000, 2100, 2300, 2500, 2560, 2584];
const MEETINGS = 30000;
const ZERO_EPOCHS = [1940, 1960];

// The loop [ , > } < < ] with any no-ops in between.
const EARLY_LOOP = /\[[^\[\]]*,[^\[\]]*>[^\[\]]*\}[^\[\]]*<[^\[\]]*<[^\[\]]*\]/;

const random = makeRandom(6);
const pick = (list) => list[Math.floor(random() * list.length)];

const swapZeros = (program) => program.map((byte) => byte || 1 + Math.floor(random() * 255));
const removeOps = (program) => program.map((byte) => (isOp(byte) ? NOOP : byte));

function copyRate(program, partners) {
  const copies = partners.filter((partner) => bytesCopied(meet(program, partner)) >= NEARLY_ALL);
  return Math.round((100 * copies.length) / partners.length);
}

console.log('% of meetings with a near-complete copy: as they were / zeros swapped / no instructions');
for (const epoch of TEST_EPOCHS) {
  const soup = soups.programs(epoch);
  const partners = Array.from({ length: PARTNERS }, () => pick(soup));
  const variants = [partners, partners.map(swapZeros), partners.map(removeOps)];

  const cells = Object.entries(known).map(
    ([name, program]) => `${name} ${variants.map((variant) => copyRate(program, variant)).join('/')}`,
  );
  console.log(epoch, cells.join('  '));
}

console.log('\nnew zeros by who leads the meeting');
for (const epoch of ZERO_EPOCHS) {
  console.log(epoch, newZeros(soups.programs(epoch), EARLY_LOOP, MEETINGS, random));
}
