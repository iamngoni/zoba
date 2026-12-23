#
#  Zoba
#  pack_icons.py
#
#  Created by Ngonidzashe Mangudya on 23/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
"""Packs icon collections into the files `zoba-draw` embeds.

    python3 -I tools/pack_icons.py LUCIDE FEATHER PHOSPHOR MATERIAL

LUCIDE is a checkout of github.com/lucide-icons/lucide, FEATHER the unpacked
npm package feather-icons, PHOSPHOR the unpacked npm package
@phosphor-icons/core, and MATERIAL the list of icons Google Fonts publishes.

A pack is text, one icon a line: its name, other names, words to find it by,
then its drawings, with a tab between each. A drawing is one or more SVG paths
with `|` between them. Material Symbols have a code point instead, because
their drawings are in a font.
"""

import gzip
import json
import re
import sys
from pathlib import Path
from xml.etree import ElementTree

OUT = Path(__file__).parent.parent / "crates/zoba-draw/assets/icons"


def number(value):
    return f"{round(float(value), 4):g}"


def circle(cx, cy, rx, ry):
    left, across = number(cx - rx), number(2 * rx)
    rx, ry = number(rx), number(ry)
    return f"M{left} {number(cy)}a{rx} {ry} 0 1 0 {across} 0a{rx} {ry} 0 1 0-{across} 0z"


def rectangle(x, y, w, h, rx, ry):
    rx, ry = min(rx, w / 2), min(ry, h / 2)
    if rx == 0 or ry == 0:
        return f"M{number(x)} {number(y)}h{number(w)}v{number(h)}h{number(-w)}z"
    arc = f"a{number(rx)} {number(ry)} 0 0 1 "
    across, down = number(w - 2 * rx), number(h - 2 * ry)
    return (
        f"M{number(x + rx)} {number(y)}h{across}{arc}{number(rx)} {number(ry)}"
        f"v{down}{arc}{number(-rx)} {number(ry)}h-{across}"
        f"{arc}{number(-rx)} {number(-ry)}v-{down}{arc}{number(rx)} {number(-ry)}z"
    )


def path(tag, at):
    """The path that looks like an SVG shape."""

    def get(name, other=0.0):
        return float(at.get(name, other))

    if tag == "path":
        return re.sub(r"\s+", " ", at["d"]).strip()
    if tag == "circle":
        return circle(get("cx"), get("cy"), get("r"), get("r"))
    if tag == "ellipse":
        return circle(get("cx"), get("cy"), get("rx"), get("ry"))
    if tag == "rect":
        rx = get("rx", at.get("ry", 0.0))
        ry = get("ry", at.get("rx", 0.0))
        return rectangle(get("x"), get("y"), get("width"), get("height"), rx, ry)
    if tag == "line":
        ends = [number(at[name]) for name in ("x1", "y1", "x2", "y2")]
        return "M{} {}L{} {}".format(*ends)
    if tag in ("polyline", "polygon"):
        places = [number(part) for part in re.split(r"[\s,]+", at["points"].strip())]
        pairs = [" ".join(places[i : i + 2]) for i in range(0, len(places), 2)]
        return "M" + "L".join(pairs) + ("z" if tag == "polygon" else "")
    raise ValueError(f"no idea how to draw <{tag}>")


def drawing(svg):
    """The paths of an SVG, and those of its faded part."""
    solid, faded = [], []
    for shape in ElementTree.fromstring(svg).iter():
        tag = shape.tag.rsplit("}", 1)[-1]
        if tag in ("svg", "g", "title"):
            continue
        if tag == "rect" and shape.get("fill") == "none":
            continue
        (faded if shape.get("opacity") else solid).append(path(tag, shape.attrib))
    return "|".join(solid), "|".join(faded)


def words(*groups):
    """Words to find an icon by, without repeats."""
    found = dict.fromkeys(
        " ".join(word.lower().replace(",", " ").split())
        for group in groups
        for word in group
        # Lucide and Phosphor also keep notes to themselves here.
        if word and word[0] not in "*$"
    )
    return ",".join(found)


def write(name, lines):
    text = "\n".join("\t".join(line) for line in sorted(lines)) + "\n"
    with open(OUT / f"{name}.txt.gz", "wb") as file:
        file.write(gzip.compress(text.encode(), 9, mtime=0))
    print(f"{name}: {len(lines)} icons")


def lucide(folder):
    lines = []
    for about in folder.glob("icons/*.json"):
        icon = json.loads(about.read_text())
        aliases = [other["name"] for other in icon.get("aliases", [])]
        solid, _ = drawing(about.with_suffix(".svg").read_text())
        lines.append(
            [about.stem, ",".join(aliases), words(icon["tags"], icon["categories"]), solid]
        )
    write("lucide", lines)


def feather(folder):
    drawings = json.loads((folder / "dist/icons.json").read_text())
    write(
        "feather",
        [
            [name, "", "", drawing(f"<svg>{inner}</svg>")[0]]
            for name, inner in drawings.items()
        ],
    )


def phosphor(folder):
    source = (folder / "dist/index.mjs").read_text()
    about = {}
    for entry in re.split(r"\n  \{\n", source)[1:]:
        name = re.search(r'name: "([^"]+)"', entry)[1]
        tags = re.search(r"tags: \[(.*?)\]", entry, re.S)[1]
        alias = re.search(r'alias: \{\s*name: "([^"]+)"', entry)
        about[name] = (re.findall(r'"([^"]+)"', tags), [alias[1]] if alias else [])
    lines = []
    for svg in (folder / "assets/regular").glob("*.svg"):
        name = svg.stem
        tags, aliases = about.get(name, ([], []))
        line = [name, ",".join(aliases), words(tags)]
        for weight in ("thin", "light", "regular", "bold", "fill"):
            file = name if weight == "regular" else f"{name}-{weight}"
            line.append(drawing((folder / f"assets/{weight}/{file}.svg").read_text())[0])
        line += drawing((folder / f"assets/duotone/{name}-duotone.svg").read_text())
        lines.append(line)
    write("phosphor", lines)


def material(file):
    listed = json.loads(file.read_text().split("\n", 1)[1])
    symbols = set(listed["families"][-3:])
    # The same icon can be listed once for each of its versions.
    icons = {
        icon["name"]: icon
        for icon in listed["icons"]
        if not symbols <= set(icon["unsupported_families"])
    }
    write(
        "material",
        [
            [name, "", words(icon["tags"], icon["categories"]), f"{icon['codepoint']:x}"]
            for name, icon in icons.items()
        ],
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for pack, source in zip((lucide, feather, phosphor, material), sys.argv[1:]):
        pack(Path(source))
