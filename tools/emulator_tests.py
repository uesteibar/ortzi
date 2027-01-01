"""Every test that needs the emulator has a line that says why, and the list of lines has a limit.

The rules are in .claude/skills/testing/SKILL.md. `just android-test` runs this.
"""

import collections
import pathlib
import re
import sys

SOURCES = pathlib.Path(__file__).resolve().parent.parent / "android/app/src"
LIST = SOURCES / "androidTest/emulator-tests.txt"


def tests(folder):
    """Class.method of each @Test in the Kotlin files of a source set."""
    for path in sorted(folder.rglob("*.kt")):
        text = path.read_text()
        classes = list(re.finditer(r"(?m)^(?:\w+ )*class (\w+)", text))
        for test in re.finditer(r"(?m)^\s*@Test\b", text):
            name = re.search(r"\bfun\s+(`[^`]+`|\w+)", text[test.end() :]).group(1).strip("`")
            owner = [c.group(1) for c in classes if c.start() < test.start()][-1]
            yield f"{owner}.{name}"


def problems():
    first, *lines = LIST.read_text().splitlines()
    limit = re.fullmatch(r"limit: (\d+)", first)
    if not limit:
        yield "the first line is not 'limit: <number>'"
        return
    listed = []
    for line in filter(None, lines):
        entry = re.fullmatch(r"(\w+\.[^#]+?)\s+# \S.*", line)
        if entry:
            listed.append(entry.group(1))
        else:
            yield f"not 'Class.method  # reason': {line}"
    found = set(tests(SOURCES / "androidTest"))
    for name in sorted(found - set(listed)):
        yield f"no line for the emulator test {name}"
    for name in sorted(set(listed) - found):
        yield f"a line but no emulator test: {name}"
    for name, times in collections.Counter(listed).items():
        if times > 1:
            yield f"{times} lines for {name}"
    if len(listed) > int(limit.group(1)):
        yield f"{len(listed)} emulator tests, and the limit is {limit.group(1)}. Only the owner raises it."
    # A test in a shared file would run on the emulator under the name of a subclass, past this list.
    for name in tests(SOURCES / "sharedTest"):
        yield f"a @Test in sharedTest: {name}"


if __name__ == "__main__":
    wrong = list(problems())
    for problem in wrong:
        print(f"{LIST.name}: {problem}", file=sys.stderr)
    sys.exit(1 if wrong else 0)
