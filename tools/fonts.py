"""Remakes the font that the phone ships, from the original Allo (SIL OFL 1.1). `just fonts` runs it.

Only what the phone never draws is cut off the variation axes, and every outline that stays is exactly the
original's. Every character and glyph stays, as chat text is arbitrary. Why each range is what it is:
docs/decisions/lean-release.md. The Mac ships its font uncut.
"""

from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parent.parent
ORIGINAL = ROOT / "docs/mocks/r3/shared/fonts/AlloVariable.woff2"
PHONE = "android/app/src/main/res/font/allo_variable.ttf"
# The phone never sets opsz, whose default is 14, and draws weights 400 to 640. The original is drawn at
# wght 400 and 900. ROND stays whole.
LIMITS = {"opsz": 14, "wght": (400, 900)}


def original() -> TTFont:
    return TTFont(ORIGINAL, recalcTimestamp=False)


def draws(variation) -> bool:
    """Whether a variation of the original moves anything inside [LIMITS]."""
    return variation.axes.get("opsz", (0, 0, 0))[1] == 0 and variation.axes.get("wght", (0, 0, 0))[1] >= 0


def main() -> None:
    # The same original and the same fontTools give the same bytes.
    font = instancer.instantiateVariableFont(original(), LIMITS)
    # The instancer writes every point of a variation anew, rounded to whole units. Both cuts are at or
    # from the default, so the original's own variations serve, less those that no longer move anything.
    variations = original()["gvar"].variations
    for glyph, kept in variations.items():
        variations[glyph] = [variation for variation in kept if draws(variation)]
        for variation in variations[glyph]:
            variation.axes.pop("opsz", None)
    font["gvar"].variations = variations
    # A TTF, not the original's WOFF2: Android reads no WOFF2.
    font.flavor = None
    font.save(ROOT / PHONE)
    print(f"{PHONE}: {(ROOT / PHONE).stat().st_size} bytes")


if __name__ == "__main__":
    main()
