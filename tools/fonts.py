"""Remakes the fonts that the apps ship, from the original Allo (SIL OFL 1.1). `just fonts` runs it.

Only the ranges of the variation axes are cut down. Every character and glyph stays, as chat text is
arbitrary. Why each range is what it is: docs/decisions/lean-release.md.
"""

from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
ORIGINAL = ROOT / "docs/mocks/r3/shared/fonts/AlloVariable.woff2"

# The phone draws weights 400 to 640 at ROND 40 and 100, and never sets opsz: 14 is its default.
PHONE = ("android/app/src/main/res/font/allo_variable.ttf", None,
         {"opsz": 14, "wght": (400, 700), "ROND": (40, 100)})
# The Mac sets opsz from the size of the text, and a drawing in a reply can ask for any weight.
MAC = ("desktop/ui/src/fonts/AlloVariable.woff2", "woff2", {"ROND": (40, 100)})


def main() -> None:
    for path, flavor, limits in (PHONE, MAC):
        # The same original and the same fontTools give the same bytes.
        font = instancer.instantiateVariableFont(TTFont(ORIGINAL, recalcTimestamp=False), limits)
        font.flavor = flavor
        font.save(ROOT / path)
        print(f"{path}: {(ROOT / path).stat().st_size} bytes")


if __name__ == "__main__":
    main()
