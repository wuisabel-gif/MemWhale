import contextlib
import io
import json
from pathlib import Path
import unittest
from unittest.mock import patch

import transfer


class TransferTest(unittest.TestCase):
    def test_rotated_conditions_and_exact_scoring(self):
        answers = [task[3] for task in transfer.TASKS]
        self.assertEqual(sorted(answers), [0, 0, 1, 1, 2, 2, 3, 3])
        prompts = []
        recalled = dict(snippets=["old", "current"], curated_snippets=["current"],
                        retrieved=True, curated_retrieved=True, retired_visible=True)

        def fake(text):
            prompts.append(text)
            return {"answer": "C or A" if "\nold\n" in text else "A"}

        with patch.object(transfer, "recall", return_value=recalled):
            with contextlib.redirect_stdout(io.StringIO()):
                summary = transfer.run("mcp", "mw", fake)
        self.assertEqual((summary["cold"], summary["memory"], summary["curated"]), (2, 0, 2))
        self.assertEqual(summary["invalid"], {"cold": 0, "memory": 8, "curated": 0})
        self.assertEqual(summary["retired_choices"], {"cold": 2, "memory": 0, "curated": 2})
        self.assertEqual(len(prompts), 24)
        for index, task in enumerate(transfer.TASKS):
            expected = [transfer.prompt(task, notes) for notes in ([], ["old", "current"], ["current"])]
            start = index % 3
            self.assertEqual(prompts[index*3:index*3+3], expected[start:] + expected[:start])

    def test_retired_note_must_disappear_from_fresh_search(self):
        retired = json.dumps({"items": [{"snippet": "Retired Harbor release channel: pine."}]})
        replies = ["Saved as memory #1.", "Saved as memory #5.", "Saved as memory #8.",
                   json.dumps({"items": []}), retired, retired]
        with patch.object(transfer, "call", side_effect=replies), patch("subprocess.run") as cli:
            with self.assertRaisesRegex(RuntimeError, "still visible"):
                transfer.recall("mcp", "mw", Path("fixture"), transfer.TASKS[0])
            self.assertEqual(cli.call_args.args[0], ["mw", "memory", "stale", "5"])

    def test_model_must_be_available_locally(self):
        models = [{"name": "demo:1"}, {"name": "demo:cloud"},
                  {"name": "demo:2", "remote_host": "example.invalid"}]
        with patch.object(transfer, "HTTPConnection") as connection:
            response = connection.return_value.getresponse.return_value
            response.status = 200
            response.read.return_value = json.dumps({"models": models})
            transfer.verify_local_model("demo:1", 11434)
            connection.assert_called_with("127.0.0.1", 11434, timeout=10)
            for name in ("missing", "demo:cloud", "demo:2"):
                with self.assertRaisesRegex(RuntimeError, "installed local"):
                    transfer.verify_local_model(name, 11434)

    def test_compare_pairs_cold_reference_and_costs(self):
        fixture = dict(snippets=["old", "current"], curated_snippets=["current"],
                       retrieved=True, curated_retrieved=True, retired_visible=True)
        cold = {transfer.prompt(task, []): "ABCD"[task[3]] for task in transfer.TASKS}
        reference_prompts = []
        candidate_prompts = []

        def generate(text, port, model):
            self.assertEqual(port, 11436)
            if model == "large:1":
                reference_prompts.append(text)
                return dict(answer="B", seconds=1.5, input_tokens=50, output_tokens=1)
            self.assertEqual(model, "small:1")
            if text in cold:
                candidate_prompts.append(text)
                return dict(answer="A", seconds=0.5, input_tokens=40, output_tokens=1)
            if "old\ncurrent" in text:
                return dict(answer=cold[text.replace("old\ncurrent", "(none)")],
                            seconds=0.75, input_tokens=60, output_tokens=2)
            return dict(answer="?", seconds=0.6, input_tokens=55)

        with (patch("shutil.which", side_effect=lambda name: name),
              patch.object(transfer, "recall", return_value=fixture),
              patch.object(transfer, "verify_local_model") as verify,
              patch.object(transfer, "generate", side_effect=generate) as generate_mock,
              contextlib.redirect_stdout(io.StringIO())):
            summary = transfer.main(["--ollama", "--model", "small:1", "--compare-model",
                                     "large:1", "--port", "11436"])
        self.assertEqual([c.args for c in verify.call_args_list], [("small:1", 11436), ("large:1", 11436)])
        self.assertEqual(generate_mock.call_count, 32)
        self.assertEqual([c.kwargs["model"] for c in generate_mock.call_args_list],
                         ["large:1"] * 8 + ["small:1"] * 24)
        self.assertEqual(reference_prompts, list(cold))
        self.assertEqual(reference_prompts, candidate_prompts)
        self.assertEqual(summary["reference"], 2)
        self.assertEqual(summary["vs_reference"], {
            "cold": dict(wins=2, ties=4, losses=2),
            "memory": dict(wins=6, ties=2, losses=0),
            "curated": dict(wins=0, ties=6, losses=2),
        })
        self.assertEqual(summary["costs"]["reference"],
                         dict(seconds=12, input_tokens=400, output_tokens=8))
        self.assertEqual(summary["costs"]["memory"],
                         dict(seconds=6, input_tokens=480, output_tokens=16))
        self.assertIsNone(summary["costs"]["curated"]["output_tokens"])

    def test_compare_requires_two_explicit_distinct_local_models(self):
        with patch.object(transfer, "HTTPConnection") as conn, contextlib.redirect_stderr(io.StringIO()):
            for args in (["--model", "base:1"], ["--ollama"], ["--ollama", "--model", "ref:1"]):
                with self.assertRaises(SystemExit):
                    transfer.main(args + ["--compare-model", "ref:1"])
            conn.assert_not_called()
        with (patch.object(transfer, "HTTPConnection") as conn,
              patch("shutil.which", side_effect=lambda name: name),
              patch.object(transfer, "run") as run):
            response = conn.return_value.getresponse.return_value
            response.status = 200
            response.read.return_value = json.dumps({"models": [
                {"name": "base:1"}, {"name": "remote:1", "remote_model": "other"},
            ]})
            for tag in ("missing:1", "remote:1"):
                with self.assertRaisesRegex(RuntimeError, "installed local"):
                    transfer.main(["--ollama", "--model", "base:1", "--compare-model", tag])
            run.assert_not_called()

    def test_pending_note_stops_run_before_approval(self):
        replies = ["Saved as memory #1."] * 3 + [json.dumps({"items": [{"snippet": "pending"}]})]
        with patch.object(transfer, "call", side_effect=replies), patch("subprocess.run") as approve:
            with self.assertRaisesRegex(RuntimeError, "before approval"):
                transfer.recall("mcp", "mw", Path("fixture"), transfer.TASKS[0])
            approve.assert_not_called()

    def test_unknown_snippet_never_reaches_model(self):
        replies = ["Saved as memory #1."] * 3 + [
            json.dumps({"items": []}), json.dumps({"items": [{"snippet": "unexpected"}]})]
        with patch.object(transfer, "call", side_effect=replies), patch("subprocess.run"):
            with self.assertRaisesRegex(RuntimeError, "Unexpected snippet"):
                transfer.run("mcp", "mw", self.fail)

    def test_retrieval_miss_does_not_inject_answer(self):
        replies = ["Saved as memory #1."] * 3 + [json.dumps({"items": []})] * 3
        with patch.object(transfer, "call", side_effect=replies), patch("subprocess.run"):
            result = transfer.recall("mcp", "mw", Path("fixture"), transfer.TASKS[0])
        self.assertEqual(result["snippets"], [])
        self.assertEqual(result["curated_snippets"], [])
        self.assertFalse(result["retrieved"])
        self.assertFalse(result["curated_retrieved"])


if __name__ == "__main__":
    unittest.main()
