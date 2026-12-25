// How did seed 4's family survive its own zeros? For each epoch: zeros, the
// share of each kind of copier, and how often each form makes a near-complete
// copy into real soup members, as they were and with zeros swapped.
//
//   SEED=4 OUT=runs/seed-4-snaps analysis/snapshots.sh $(seq 4200 8 4400)
//   node analysis/adaptation.js
const { PROGRAM_LEN, FILLER, NOOP, makeRandom, meet, bytesCopied, newZeros } = require('./common.js');
const { Label, label } = require('./behaviour.js');
const soups = require('./snapshot.js').open('seed-4-snaps');
const { seed4early, seed4fixed } = require('./programs.json');

const PARTNERS = 500;
const NEAR_COMPLETE = 0.9;
const MEETINGS = 30000;
const ZERO_EPOCHS = [4280, 4288, 4296];

// The loop [ , < } ] with any no-ops in between.
const EARLY_LOOP = /\[[^\[\]]*,[^\[\]]*<[^\[\]]*\}[^\[\]]*\]/;

// Only the partner's zeros should matter, so replace the program's own.
const withoutZeros = (program) => program.map((byte) => byte || FILLER);
const forms = {
  early: withoutZeros(seed4early),
  fixed: withoutZeros(seed4fixed),
  mirror: withoutZeros(seed4fixed).reverse(),
};

const random = makeRandom(4);
const clean = Array(PROGRAM_LEN).fill(NOOP);
const percent = (count, total) => `${((100 * count) / total).toFixed(1)}%`;

function copyRate(program, partners) {
  const enough = NEAR_COMPLETE * bytesCopied(meet(program, clean));
  const copies = partners.filter((partner) => bytesCopied(meet(program, partner)) >= enough);
  return Math.round((100 * copies.length) / partners.length);
}

console.log('epoch  zeros  stopped by zeros  not stopped | % near-complete copies: soup / zeros swapped');
for (const epoch of soups.epochs().filter((saved) => saved % 8 === 0)) {
  const soup = soups.programs(epoch);
  const labels = soup.map(label);
  const share = (kind) => percent(labels.filter((found) => found === kind).length, soup.length);
  const zeros = soup.flat().filter((byte) => byte === 0).length;

  const partners = Array.from({ length: PARTNERS }, () => soup[Math.floor(random() * soup.length)]);
  const swapped = partners.map((partner) =>
    partner.map((byte) => byte || 1 + Math.floor(random() * 255)),
  );
  const rates = Object.entries(forms).map(
    ([name, form]) => `${name} ${copyRate(form, partners)}/${copyRate(form, swapped)}`,
  );

  console.log(
    epoch, percent(zeros, soup.length * PROGRAM_LEN), share(Label.StoppedByZeros),
    share(Label.NotStopped), '|', rates.join('  '),
  );
}

console.log('\nnew zeros by who leads the meeting');
for (const epoch of ZERO_EPOCHS) {
  console.log(epoch, newZeros(soups.programs(epoch), EARLY_LOOP, MEETINGS, random));
}
