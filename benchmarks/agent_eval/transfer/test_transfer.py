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
