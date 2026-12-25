// How many of seed 4's zero-proof copiers carry the rearrangement made in epoch
// 4,299? It put one comma's byte in three places, 3 and 15 cells apart.
//   target/release/primordial-soup --task trace --seed 4
//   node analysis/inherited.js
const fs = require('fs');
const path = require('path');
const { Label, label } = require('./behaviour.js');

const FILE = path.join(__dirname, '../runs/seed-4/ancestry.jsonl');
const COMMA_BIRTH = '0,6923579'; // epoch, cell
const SPACING = [3, 15];

function isRearranged({ births }) {
  const cells = births.flatMap((birth, cell) => (String(birth) === COMMA_BIRTH ? [cell] : []));

  // Children are mirror images, so look both ways.
  return [1, -1].some((side) =>
    cells.some((cell) => SPACING.every((gap) => cells.includes(cell + side * gap))),
  );
}

const lines = fs.readFileSync(FILE, 'utf8').trim().split('\n');
const { epoch } = JSON.parse(lines.at(-1));
const zeroProof = lines
  .filter((line) => line.startsWith(`{"epoch":${epoch},`))
  .map((line) => JSON.parse(line))
  .filter(({ program }) => label(program) === Label.NotStopped);

const carriers = zeroProof.filter(isRearranged).length;
console.log(`epoch ${epoch}: ${carriers} of ${zeroProof.length} zero-proof copiers carry it`);
