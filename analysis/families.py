"""Groups the replicators of a traced run into families.

A replicator joins the family whose founder it shares at least half of its
source bytes with. Otherwise it founds a new one.

    python analysis/families.py SEED
"""

import json
import sys
from collections import Counter
from pathlib import Path

MIN_SHARED = 0.5
SHOWN = 4
OPS = set(b"<>{}-+.,[]")


def printable(program):
    return "".join("0" if b == 0 else chr(b) if b in OPS else "·" for b in program)


def group(records):
    families = []

    for record in records:
        births = {tuple(birth) for birth in record["births"]}
        shared = lambda family: len(births & family["births"]) / len(family["births"])
        best = max(families, key=shared, default=None)

        if best is None or shared(best) < MIN_SHARED:
            best = {"births": births, "founder": record, "epochs": Counter()}
            families.append(best)

        best["epochs"][record["epoch"]] += 1

    return families


def main():
    seed = sys.argv[1]
    path = Path(__file__).parent.parent / "runs" / f"seed-{seed}" / "ancestry.jsonl"

    with path.open(encoding="utf-8") as lines:
        records = [json.loads(line) for line in lines]

    families = group(records)
    last = records[-1]["epoch"]
    print(f"seed {seed}: {len(records)} records, {len(families)} families, last epoch {last}")

    for family in sorted(families, key=lambda f: -f["epochs"].total())[:SHOWN]:
        founder, epochs = family["founder"], family["epochs"]
        print(
            f"\nborn {founder['epoch']} in slot {founder['slot']}, last seen {max(epochs)}, "
            f"{epochs.total()} records, {epochs[last]} in the last epoch"
        )
        for role in ("left", "right", "program"):
            print(f"  {role:8}{printable(founder[role])}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
