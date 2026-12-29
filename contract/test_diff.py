"""The verdict of the contract diff. Run with `just drift-test`."""

import copy
import unittest
from pathlib import Path

import diff

USED = (frozenset({"session.resume"}), frozenset({"message.delta"}))


def ref(name):
    return {"$ref": f"#/components/schemas/{name}"}


def method(name, params, result):
    return {"name": name, "summary": "s", "params": [{"name": "params", "schema": ref(params)}],
            "result": {"name": "result", "schema": ref(result)}}


def obj(**properties):
    return {"type": "object", "properties": properties}


STRING = {"type": "string"}

PIN = {
    "methods": [method("session.resume", "Ask", "Answer"), method("billing.charge", "Ask", "Bill")],
    "x-notifications": [{"name": "message.delta", "params": [{"name": "payload", "schema": ref("Ask")}]}],
    "components": {"schemas": {
        "Ask": obj(id=STRING),
        "Answer": obj(info={"anyOf": [ref("Info"), {"type": "null"}]}),
        "Info": obj(model=STRING),
        "Bill": obj(total={"type": "integer"}),
    }},
}


def changed(edit):
    new = copy.deepcopy(PIN)
    edit(new)
    return diff.compare(PIN, new, *USED)


class Verdict(unittest.TestCase):
    def test_new_words_about_a_method_are_no_change(self):
        def edit(new):
            new["methods"][0]["summary"] = "another"
            new["components"]["schemas"]["Info"]["description"] = "another"

        self.assertEqual(changed(edit).verdict, diff.SAME)

    def test_a_field_deep_in_a_used_answer_counts_as_used(self):
        result = changed(lambda new: new["components"]["schemas"]["Info"]["properties"]
                         .update(title=STRING))
        self.assertEqual(result.verdict, diff.USED_CHANGED)
        self.assertIn("+ result.info.title: string", result.render())

    def test_a_new_object_is_one_line_however_much_is_in_it(self):
        result = changed(lambda new: new["components"]["schemas"]["Answer"]["properties"]
                         .update(cache=obj(at=STRING, why=obj(kind=STRING))))
        self.assertIn("+ result.cache: object", result.render())
        self.assertNotIn("result.cache.", result.render())

    def test_a_change_of_a_method_that_ortzi_never_calls_is_unused(self):
        result = changed(lambda new: new["components"]["schemas"]["Bill"]["properties"]
                         .update(total=STRING))
        self.assertEqual(result.verdict, diff.UNUSED_CHANGED)

    def test_a_used_event_that_is_gone_counts_as_used(self):
        result = changed(lambda new: new["x-notifications"].clear())
        self.assertEqual(result.verdict, diff.USED_CHANGED)


class UsedNames(unittest.TestCase):
    def test_the_core_source_of_this_tree_is_read(self):
        source = (Path(__file__).parents[1] / "core/src/gateway/wire.rs").read_text()
        methods, events = diff.used_names(source)
        self.assertIn("prompt.submit", methods)
        self.assertIn("message.delta", events)
        # An arm with two names gives both.
        self.assertIn("approval.request", events)
        self.assertIn("clarify.request", events)

    def test_a_source_in_another_shape_is_an_error_not_an_empty_list(self):
        with self.assertRaises(diff.DriftError):
            diff.used_names("fn nothing() {}")


if __name__ == "__main__":
    unittest.main()
