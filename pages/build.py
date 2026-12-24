"""Fills the page templates with the real source code and programs.

    python pages/build.py
"""

import json
from pathlib import Path

PAGES = Path(__file__).parent
ROOT = PAGES.parent
TESTS_START = "#[cfg(test)]"


def script_json(value):
    return json.dumps(value, ensure_ascii=False).replace("</", "<\\/")


def build(page, parts):
    html = (PAGES / page / "template.html").read_text(encoding="utf-8")

    for marker, text in parts.items():
        assert html.count(marker) == 1, f"{page}: {marker}"
        html = html.replace(marker, text)

    (PAGES / page / "index.html").write_text(html, encoding="utf-8", newline="\n")


def main():
    vm = (ROOT / "analysis" / "vm.js").read_text(encoding="utf-8")
    source = (ROOT / "src" / "vm.rs").read_text(encoding="utf-8").splitlines()
    known = json.loads((ROOT / "analysis" / "programs.json").read_text(encoding="utf-8"))
    shown = {name: known[name] for name in ("early", "late")}

    # An indented #[cfg(test)] appears earlier, so match the whole line.
    listing = source[: source.index(TESTS_START)]
    build("vm-walkthrough", {"/*SRC*/": script_json(listing), "/*VM*/": vm})
    build("soup-crash", {"/*FAM*/": script_json(shown), "/*VM*/": vm})


if __name__ == "__main__":
    main()
