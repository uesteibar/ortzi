"""What changed between two gateway contracts, and whether Ortzi uses any of it.

    /usr/bin/python3 contract/diff.py old.openrpc.json new.openrpc.json

What Ortzi uses is read from the core's own source, so there is no second list to keep. A method
or an event counts as used by its name: any change of its shape is then worth a look.
"""

import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
WIRE = REPO / "core" / "src" / "gateway" / "wire.rs"

SAME = "same"
UNUSED_CHANGED = "changed, nothing used"
USED_CHANGED = "changed and used"

ADDED, REMOVED, CHANGED = "added", "removed", "changed"
METHOD, EVENT = "method", "event"
# The lists of the contract file, and what one entry of each is.
CATALOGS = (
    ("methods", METHOD, "method"),
    ("x-canonical-methods", METHOD, "canonical method"),
    ("x-notifications", EVENT, "event"),
    ("x-server-requests", None, "server request"),
)
# A field of a used method or event is one line. More than this many is cut.
MOST_LINES = 30
# Limits of a value that are part of its shape.
LIMITS = ("default", "pattern", "minimum", "maximum", "minLength", "maxLength", "minItems",
          "maxItems", "maxProperties")


class DriftError(Exception):
    """The check could not be made."""


def used_names(source):
    """(methods, events) that the core names in `gateway/wire.rs`."""
    variants = re.search(r"enum Method \{(.*?)\}", source, re.S)
    names = re.search(r"fn name\(self\).*?\n    \}", source, re.S)
    signal = re.search(r"fn signal\(&self\).*?\n    \}", source, re.S)
    methods = set(re.findall(r'Method::\w+ => "([^"]+)"', names[0])) if names else set()
    arms = re.findall(r'((?:"[^"]+"\s*\|\s*)*"[^"]+")\s*=>', signal[0]) if signal else []
    events = {name for arm in arms for name in re.findall(r'"([^"]+)"', arm)}
    wanted = len(re.findall(r"^\s*\w+,", variants[1], re.M)) if variants else 0
    if not methods or not events or len(methods) != wanted:
        raise DriftError("cannot read the used names: core/src/gateway/wire.rs has another shape "
                         "than contract/diff.py expects")
    return frozenset(methods), frozenset(events)


def shape(schema, components, path, out, seen=()):
    """Writes into *out* one line for each field below *path*: what may stand there."""
    if "$ref" in schema:
        name = schema["$ref"].rsplit("/", 1)[-1]
        if name in seen:
            out[path] = f"{name} again"
        else:
            shape(components[name], components, path, out, (*seen, name))
        return
    branches = schema.get("anyOf") or schema.get("oneOf")
    if branches:
        some = [branch for branch in branches if branch.get("type") != "null"]
        kinds = []
        for index, branch in enumerate(some):
            label = branch.get("$ref", "").rsplit("/", 1)[-1] or str(index)
            below = path if len(some) == 1 else f"{path}<{label}>"
            shape(branch, components, below, out, seen)
            kinds.append(out[below] if len(some) == 1 else out.pop(below))
            if len(some) > 1 and any(key.startswith((f"{below}.", f"{below}[")) for key in out):
                kinds[-1] = f"{kinds[-1]} {label}"
        null = ["null"] if len(some) < len(branches) else []
        out[path] = " | ".join([*sorted(kinds), *null])
        return
    kind = schema.get("type", "any")
    kind = " | ".join(kind) if isinstance(kind, list) else kind
    if "enum" in schema:
        kind += f" of {json.dumps(sorted(schema['enum'], key=str))}"
    if "const" in schema:
        kind += f" = {json.dumps(schema['const'])}"
    for limit in LIMITS:
        if schema.get(limit) is not None:
            kind += f", {limit} {json.dumps(schema[limit])}"
    out[path] = kind
    required = schema.get("required", [])
    for name, child in schema.get("properties", {}).items():
        shape(child, components, f"{path}.{name}", out, seen)
        if name in required:
            out[f"{path}.{name}"] += ", required"
    if isinstance(schema.get("additionalProperties"), dict):
        shape(schema["additionalProperties"], components, f"{path}{{}}", out, seen)
    if "items" in schema:
        shape(schema["items"], components, f"{path}[]", out, seen)


def catalog(document, key):
    """name → {field path: what may stand there} of one list of the contract."""
    components = document.get("components", {}).get("schemas", {})
    entries = {}
    for entry in document.get(key, []):
        fields = {}
        for part in [*entry.get("params", []), *filter(None, [entry.get("result")])]:
            shape(part["schema"], components, part["name"], fields)
        entries[entry["name"]] = fields
    return entries


@dataclass
class Entry:
    what: str
    name: str
    change: str
    used: bool
    details: list = field(default_factory=list)


def field_lines(old, new):
    lines, whole = [], []
    for path in sorted(old.keys() | new.keys()):
        # A field that came or went as a whole is one line, without what is inside it.
        if any(path.startswith(f"{parent}.") for parent in whole):
            continue
        if (path in old) != (path in new):
            whole.append(path)
        if path not in old:
            lines.append(f"+ {path}: {new[path]}")
        elif path not in new:
            lines.append(f"- {path}: {old[path]}")
        elif old[path] != new[path]:
            lines.append(f"~ {path}: {old[path]} -> {new[path]}")
    return lines


@dataclass
class Diff:
    entries: list
    # Used names that the new contract does not describe.
    unlisted: list

    @property
    def verdict(self):
        if any(entry.used and entry.change != ADDED for entry in self.entries):
            return USED_CHANGED
        return UNUSED_CHANGED if self.entries else SAME

    def render(self):
        """The difference as Markdown: what Ortzi uses first and field by field, the rest by name."""
        blocks = []
        used = [entry for entry in self.entries if entry.used]
        if used:
            lines = ["### Used by Ortzi", ""]
            for entry in used:
                lines.append(f"- {entry.change} {entry.what} `{entry.name}` (used)")
                if entry.details:
                    more = len(entry.details) - MOST_LINES
                    lines += ["", "  ```diff", *(f"  {line}" for line in entry.details[:MOST_LINES])]
                    lines += [f"  … and {more} more lines"] if more > 0 else []
                    lines += ["  ```", ""]
            blocks.append("\n".join(lines).rstrip())
        for _, _, what in CATALOGS:
            rows = []
            for change in (ADDED, REMOVED, CHANGED):
                names = [f"`{e.name}`" for e in self.entries
                         if not e.used and e.what == what and e.change == change]
                if names:
                    rows.append(f"- {change} ({len(names)}): {', '.join(names)}")
            if rows:
                blocks.append("\n".join([f"### Not used: {what}s", "", *rows]))
        if self.unlisted:
            names = ", ".join(f"`{name}`" for name in self.unlisted)
            blocks.append("### Used by Ortzi and not in the contract\n\nOnly the suites prove "
                          f"these: {names}")
        return "\n\n".join(blocks) or "The contracts describe the same shapes."


def compare(old, new, methods, events):
    used = {METHOD: methods, EVENT: events, None: frozenset()}
    entries, listed = [], {METHOD: set(), EVENT: set(), None: set()}
    for key, kind, what in CATALOGS:
        before, after = catalog(old, key), catalog(new, key)
        listed[kind] |= after.keys()
        for name in sorted(before.keys() | after.keys()):
            if name not in before:
                entries.append(Entry(what, name, ADDED, name in used[kind]))
            elif name not in after:
                entries.append(Entry(what, name, REMOVED, name in used[kind]))
            elif before[name] != after[name]:
                entries.append(Entry(what, name, CHANGED, name in used[kind],
                                     field_lines(before[name], after[name])))
    unlisted = sorted((methods - listed[METHOD]) | (events - listed[EVENT]))
    return Diff(entries, unlisted)


def main(argv):
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        old, new = (json.loads(Path(path).read_text()) for path in argv)
        result = compare(old, new, *used_names(WIRE.read_text()))
    except (DriftError, OSError, ValueError, KeyError) as error:
        print(f"drift: {error}", file=sys.stderr)
        return 2
    print(f"{result.render()}\n\nContract: {result.verdict}")
    return 1 if result.verdict == USED_CHANGED else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
