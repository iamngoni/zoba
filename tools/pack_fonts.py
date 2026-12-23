#
#  Zoba
#  pack_fonts.py
#
#  Created by Ngonidzashe Mangudya on 23/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#

"""Packs the names of Google's font families into zoba-fonts.

Usage: python3 -I tools/pack_fonts.py METADATA

METADATA is https://fonts.google.com/metadata/fonts, saved to a file. Each line
of what comes out is a family: its name, what kind it is, its styles, and
whether they can be anything in between. The most used come first.
"""

import gzip
import json
import pathlib
import sys

KINDS = {
    "Sans Serif": "sans",
    "Serif": "serif",
    "Display": "display",
    "Handwriting": "script",
    "Monospace": "mono",
}

OUT = pathlib.Path(__file__).parent.parent / "crates/zoba-fonts/assets/families.txt.gz"


def line(family: dict) -> str:
    varies = any(axis["tag"] == "wght" for axis in family["axes"])
    parts = [
        family["family"],
        KINDS[family["category"]],
        ",".join(family["fonts"]),
        "varies" if varies else "",
    ]
    assert not any("\t" in part or "\n" in part for part in parts), parts
    return "\t".join(parts)


def main() -> None:
    families = json.loads(pathlib.Path(sys.argv[1]).read_text())["familyMetadataList"]
    families.sort(key=lambda family: (family["popularity"], family["family"]))
    text = "\n".join(line(family) for family in families) + "\n"
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(gzip.compress(text.encode(), 9, mtime=0))
    print(f"{len(families)} families, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    main()
