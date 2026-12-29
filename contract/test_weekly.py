"""What the weekly run of `just drift` passes and fails. Run with `just drift-test`."""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import diff  # noqa: E402
import drift  # noqa: E402
from test_diff import PIN, STRING  # noqa: E402

PINNED = {"release": "1.0.0", "commit": "a" * 40}


def contract(schema=None):
    new = json.loads(json.dumps(PIN))
    if schema:
        new["components"]["schemas"][schema]["properties"]["more"] = STRING
    return json.dumps(new).encode()


class Weekly(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.results = Path(folder.name)

    def run_check(self, content, suite=drift.PASSED, weekly=True):
        """(exit code, output, how often upstream was asked for the contract)"""
        out = io.StringIO()
        with mock.patch.object(drift, "RESULTS", self.results), \
                mock.patch.object(drift, "REPO", self.results), \
                mock.patch.object(drift, "newest_release", return_value="v1.1.0"), \
                mock.patch.object(drift, "pinned", return_value=(PINNED, PIN)), \
                mock.patch.object(drift, "contract_at", return_value=("b" * 40, content)) as at, \
                mock.patch.object(drift, "run_suite", return_value=suite), \
                mock.patch.object(diff, "used_names",
                                  return_value=({"session.resume"}, {"message.delta"})), \
                contextlib.redirect_stdout(out):
            code = drift.check(None, "core", weekly=weekly)
        return code, out.getvalue(), at.call_count

    def test_a_release_with_a_committed_result_passes_with_its_verdict(self):
        (self.results / "1.1.0.md").write_text(
            "# Hermes 1.1.0\n\n- Contract: changed and used\n- Result: a fix first\n")
        code, out, asked = self.run_check(contract("Info"))
        self.assertEqual((code, asked), (0, 0))
        self.assertEqual(out.count("\n"), 1)
        self.assertIn("changed and used", out)
        self.assertIn("a fix first", out)

    def test_a_new_release_that_changes_what_is_used_fails_and_says_what_to_do(self):
        code, out, _ = self.run_check(contract("Info"))
        self.assertEqual(code, 1)
        self.assertIn("run `just drift v1.1.0` and commit the result", out)

    def test_a_new_release_that_changes_nothing_used_passes(self):
        code, out, _ = self.run_check(contract("Bill"))
        self.assertEqual(code, 0)
        self.assertNotIn("commit the result", out)

    def test_a_run_by_hand_checks_again_whatever_was_recorded(self):
        (self.results / "1.1.0.md").write_text("# Hermes 1.1.0\n")
        code, _, asked = self.run_check(contract("Info"), weekly=False)
        self.assertEqual((code, asked), (1, 1))


if __name__ == "__main__":
    unittest.main()
