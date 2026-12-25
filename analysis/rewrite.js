// The meeting in epoch 4,299 of seed 4 that produced the zero-proof form.
// Whose code changed the program, and did the partner's zeros cause it?
//   node analysis/rewrite.js
const { fresh, step } = require('./vm.js');
const { PROGRAM_LEN, halves, printable } = require('./common.js');
const { label } = require('./behaviour.js');
const { seed4before, seed4partner } = require('./programs.json');

const COPY_FROM_1 = ','.charCodeAt(0);
const COPY_FROM_0 = '.'.charCodeAt(0);
const REPLACEMENT = 'a'.charCodeAt(0);
const NAMES = ['not a copier', 'stopped by zeros', 'not stopped'];

const describe = (program) => `${printable(program)}  ${NAMES[label(program)]}`;

/// Runs the meeting and lists every write that changed the left program.
function watch(left, right) {
  const state = fresh([...left, ...right]);
  const writes = [];

  while (!state.halt) {
    const { ip, h0, h1 } = state;
    const op = state.t[ip];
    const before = state.t.slice(0, PROGRAM_LEN);
    step(state);

    const target = op === COPY_FROM_1 ? h0 : op === COPY_FROM_0 ? h1 : -1;
    if (target >= 0 && target < PROGRAM_LEN && before[target] !== state.t[target]) {
      writes.push({ ip, from: target === h0 ? h1 : h0, target });
    }
  }

  return { writes, result: halves(state)[0] };
}

function report(title, right) {
  const { writes, result } = watch(seed4before, right);
  const own = writes.filter(({ ip }) => ip < PROGRAM_LEN).length;

  console.log(`\n${title}`);
  console.log(`after   ${describe(result)}`);
  console.log(`${writes.length} writes changed it, ${own} by its own code`);
  if (writes.length) {
    console.log(writes.map(({ ip, from, target }) => `cell ${ip}: ${from}->${target}`).join(', '));
  }
}

console.log(`before  ${describe(seed4before)}`);
console.log(`partner ${describe(seed4partner)}`);
report('as it happened', seed4partner);

const zeroCells = seed4partner.flatMap((byte, cell) => (byte === 0 ? [cell] : []));
for (const cell of zeroCells) {
  report(`partner's zero in cell ${cell} swapped`, seed4partner.with(cell, REPLACEMENT));
}

report('all zeros swapped', seed4partner.map((byte) => byte || REPLACEMENT));
