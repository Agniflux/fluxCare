"""Builds the bundled Katagami font files for fluxCare.

The design system sets all text at weight 400, so each variable font is pinned
to wght=400 and subset to Latin before being written as WOFF2. Katagami is
licensed under the SIL Open Font License 1.1, which allows bundling and
subsetting; the licence ships next to the fonts.

Usage (needs fontTools and brotli):
    python -I scripts/build-fonts.py <folder with KatagamiText[wght].ttf and KatagamiRound[wght].ttf>
The default folder is the per-user Windows font folder.
"""

import os
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src" / "assets" / "fonts"

FACES = {
    "KatagamiText[wght].ttf": "katagami-text-400-latin.woff2",
    "KatagamiRound[wght].ttf": "katagami-round-400-latin.woff2",
}

# Latin, Latin-1, Latin Extended-A, common punctuation and symbols.
UNICODES = (
    "U+0000-024F,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+20AC,"
    "U+2122,U+2190-2193,U+2212,U+2215,U+FEFF,U+FFFD"
)


def build(source: Path, target: Path) -> None:
    font = TTFont(source)
    if "fvar" in font:
        font = instancer.instantiateVariableFont(font, {"wght": 400})
    options = subset.Options()
    options.flavor = "woff2"
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    options.notdef_outline = True
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=subset.parse_unicodes(UNICODES))
    subsetter.subset(font)
    font.flavor = "woff2"
    font.save(target)
    print(f"wrote {target.relative_to(ROOT)} ({target.stat().st_size // 1024} KB)")


def main() -> None:
    default = Path(os.environ.get("LOCALAPPDATA", "")) / "Microsoft" / "Windows" / "Fonts"
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else default
    OUT.mkdir(parents=True, exist_ok=True)
    for name, out_name in FACES.items():
        source = folder / name
        if not source.exists():
            sys.exit(f"Missing {source}. Install Katagami or pass the folder that holds it.")
        build(source, OUT / out_name)


if __name__ == "__main__":
    main()
