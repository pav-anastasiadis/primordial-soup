// Replays the meeting that produced a replicator and measures it and its
// parents. Without an epoch and slot, takes the first replicator recorded.
//   node analysis/founder.js SEED [EPOCH SLOT]
const fs = require('fs');
const path = require('path');
const readline = require('readline');
const {
  PROGRAM_LEN, makeRandom, randomProgram, meet, halves, lineageSurvives, isReplicator, printable,
} = require('./common.js');

const PASS_TRIALS = 400;
const MEETINGS = 400;
const LUCK_TRIALS = 20000;

const [seed, epoch, slot] = process.argv.slice(2).map(Number);
const random = makeRandom(seed);

async function findRecord() {
  const file = path.join(__dirname, `../runs/seed-${seed}/ancestry.jsonl`);
  const lines = readline.createInterface({ input: fs.createReadStream(file) });

  for await (const line of lines) {
    const wanted = `{"epoch":${epoch},`;
    if (epoch && !line.startsWith(wanted)) {
      continue;
    }

    const record = JSON.parse(line);
    if (!epoch || record.slot === slot) {
      return record;
    }
  }

  throw new Error('no such replicator');
}

function passRate(program) {
  let passes = 0;
  for (let trial = 0; trial < PASS_TRIALS; trial++) {
    passes += lineageSurvives(program, () => randomProgram(random));
  }

  return `${((100 * passes) / PASS_TRIALS).toFixed(1)}%`;
}

const countReplicators = (state) => halves(state).filter((half) => isReplicator(half, random)).length;

/// Mean replicators left after a meeting with noise, over both sides.
function growth(program) {
  let left = 0;
  let right = 0;
  for (let meeting = 0; meeting < MEETINGS; meeting++) {
    left += countReplicators(meet(program, randomProgram(random)));
    right += countReplicators(meet(randomProgram(random), program));
  }

  return { asLeft: left / MEETINGS, asRight: right / MEETINGS, mean: (left + right) / 2 / MEETINGS };
}

const mirrored = (program) =>
  program.filter((byte, cell) => byte === program[PROGRAM_LEN - 1 - cell]).length;

findRecord().then((record) => {
  console.log(`seed ${seed}, epoch ${record.epoch}, slot ${record.slot}`);

  for (const role of ['left', 'right', 'program']) {
    const program = record[role];
    console.log(role.padEnd(8), printable(program));
    console.log(`         passes ${passRate(program)}, mirrored ${mirrored(program)}/64`);
  }

  const half = record.slot === record.left_slot ? 0 : 1;
  const state = meet(record.left, record.right);
  const made = halves(state)[half];
  const mutated = made.filter((byte, cell) => byte !== record.program[cell]).length;
  console.log(`replay: ${state.halt}, ${mutated} bytes differ from the record`);
  console.log('origin of each byte:', state.o.slice(half * PROGRAM_LEN, (half + 1) * PROGRAM_LEN).join(' '));
  console.log('replicators after a meeting with noise:', growth(record.program));

  let lucky = 0;
  for (let trial = 0; trial < LUCK_TRIALS; trial++) {
    lucky += countReplicators(meet(record.left, randomProgram(random))) > 0;
  }
  console.log(`left parent + random partner gives a replicator: ${((100 * lucky) / LUCK_TRIALS).toFixed(2)}%`);
});
