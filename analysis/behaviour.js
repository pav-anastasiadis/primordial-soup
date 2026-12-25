// Labels a program by what it does as the left partner.
const { PROGRAM_LEN, NOOP, lineageSurvives } = require('./common.js');

const Label = { NotCopier: 0, StoppedByZeros: 1, NotStopped: 2 };
const LABEL_GENERATIONS = 2;

const clean = Array(PROGRAM_LEN).fill(NOOP);
const holed = clean.map((byte, cell) => (cell % 8 === 4 ? 0 : byte));

function label(program) {
  if (!lineageSurvives(program, () => clean, LABEL_GENERATIONS)) {
    return Label.NotCopier;
  }

  return lineageSurvives(program, () => holed, LABEL_GENERATIONS)
    ? Label.NotStopped
    : Label.StoppedByZeros;
}

module.exports = { Label, label };
