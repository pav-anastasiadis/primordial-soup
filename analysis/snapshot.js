// Reads the files that snapshots.sh writes.
const fs = require('fs');
const path = require('path');
const { PROGRAM_LEN } = require('./common.js');

const HEADER_BYTES = 48;
const RUNS = path.join(__dirname, '../runs');

function open(name) {
  const dir = path.join(RUNS, name);

  const epochs = () =>
    fs.readdirSync(dir)
      .filter((file) => file.endsWith('.part'))
      .map((file) => parseInt(file, 10))
      .sort((a, b) => a - b);

  function programs(epoch) {
    const bytes = fs.readFileSync(path.join(dir, `${epoch}.part`)).subarray(HEADER_BYTES);
    return Array.from({ length: bytes.length / PROGRAM_LEN }, (_, slot) => [
      ...bytes.subarray(slot * PROGRAM_LEN, (slot + 1) * PROGRAM_LEN),
    ]);
  }

  return { epochs, programs };
}

module.exports = { open };
