// Labels every program in the snapshots by behaviour, for pages/soup-crash.
//   analysis/snapshots.sh && node analysis/frames.js
//
// One JSON record per epoch. `c` holds one character per program:
//   'A' + 8 * label + zero bucket
const fs = require('fs');
const path = require('path');
const { PROGRAM_LEN } = require('./common.js');
const { Label, label } = require('./behaviour.js');
const soups = require('./snapshot.js').open('crash');

const OUT = path.join(__dirname, '../pages/soup-crash/frames.json');
const BUCKET_LIMITS = [1, 2, 4, 7, 11, 16, 24];

function frame(epoch) {
  const programs = soups.programs(epoch);
  const counts = [0, 0, 0];
  let zeros = 0;
  let c = '';

  for (const program of programs) {
    const kind = label(program);
    const holes = program.filter((byte) => byte === 0).length;
    const bucket = BUCKET_LIMITS.filter((limit) => holes >= limit).length;

    counts[kind]++;
    zeros += holes;
    c += String.fromCharCode(65 + 8 * kind + bucket);
  }

  const percent = (count, total) => +((100 * count) / total).toFixed(2);
  return {
    e: epoch,
    zero: percent(zeros, programs.length * PROGRAM_LEN),
    fragile: percent(counts[Label.StoppedByZeros], programs.length),
    immune: percent(counts[Label.NotStopped], programs.length),
    c,
  };
}

const frames = soups.epochs().map((epoch) => JSON.stringify(frame(epoch)));
fs.writeFileSync(OUT, `[\n${frames.join(',\n')}\n]`);
console.log(`${frames.length} frames`);
