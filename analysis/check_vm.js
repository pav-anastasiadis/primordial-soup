// Compares vm.js with the Rust interpreter on 6,000 tapes.
//   cargo test write_vm_cases -- --ignored && node analysis/check_vm.js
const fs = require('fs');
const path = require('path');
const { fresh, step } = require('./vm.js');

const CASES = path.join(__dirname, '../target/vm_cases.jsonl');
const cases = fs.readFileSync(CASES, 'utf8').trim().split('\n').map((line) => JSON.parse(line));

const mismatches = cases.filter((expected) => {
  const state = fresh(expected.input);
  while (!state.halt) {
    step(state);
  }

  return (
    state.halt !== expected.halt ||
    String([...state.t]) !== String(expected.tape) ||
    String(state.o) !== String(expected.origins)
  );
});

console.log(`${mismatches.length} mismatches in ${cases.length} tapes`);
process.exitCode = mismatches.length ? 1 : 0;
