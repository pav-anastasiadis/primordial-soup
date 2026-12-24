// Reads the files that snapshots.sh writes.
const fs = require('fs');
const path = require('path');
const { PROGRAM_LEN } = require('./common.js');

const HEADER_BYTES = 48;
const DIR = path.join(__dirname, '../runs/crash');

const epochs = () =>
  fs.readdirSync(DIR)
    .filter((name) => name.endsWith('.part'))
    .map((name) => parseInt(name, 10))
    .sort((a, b) => a - b);

function programs(epoch) {
  const bytes = fs.readFileSync(path.join(DIR, `${epoch}.part`)).subarray(HEADER_BYTES);
  return Array.from({ length: bytes.length / PROGRAM_LEN }, (_, slot) => [
    ...bytes.subarray(slot * PROGRAM_LEN, (slot + 1) * PROGRAM_LEN),
  ]);
}

module.exports = { epochs, programs };
