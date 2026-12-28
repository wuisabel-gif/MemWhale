"""Matched project-convention questions across two synthetic MCP clients."""
import argparse
from http.client import HTTPConnection
import json
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
from time import monotonic

MODEL = "qwen2.5:0.5b"
LETTERS = "ABCD"
MODES = ("cold", "memory", "curated")
# Topic, setting, four choices, correct index. Each letter is correct twice.
TASKS = [
    ("Harbor", "release channel", "ash oak elm pine", 2),
    ("Orchid", "test runner", "iris rose fern flax", 0),
    ("Meteor", "build profile", "blue red gold green", 3),
    ("Coral", "cache namespace", "sand wave lake pond", 1),
    ("Tundra", "log bucket", "wolf bear fox hare", 3),
    ("Comet", "worker queue", "sun moon star sky", 2),
    ("Quartz", "runner pool", "ruby jade opal onyx", 1),
    ("Summit", "deploy region", "east west north south", 0),
]


def call(binary, root, client, tool, args):
    """Start one isolated stdio session, keeping only the tools/call response."""
    project = root / "project"
    project.mkdir(exist_ok=True)
    messages = [
        dict(id=1, method="initialize", params=dict(protocolVersion="2025-06-18",
             capabilities={}, clientInfo=dict(name=client, version="1"))),
        dict(method="notifications/initialized"),
        dict(id=2, method="tools/call", params=dict(name=tool,
             arguments=dict(args, project_path=str(project)))),
    ]
    data = "".join(json.dumps(dict(m, jsonrpc="2.0")) + "\n" for m in messages)
    result = subprocess.run(
        [binary], input=data, text=True, cwd=project, check=True, timeout=30,
        env=dict(HOME=str(root), MEMORYWHALE_DATA_DIR=str(root)), capture_output=True)
    reply = next(m for m in map(json.loads, result.stdout.splitlines()) if m.get("id") == 2)
    if "error" in reply or reply["result"].get("isError"):
        raise RuntimeError(f"{client} {tool} failed")
    return reply["result"]["content"][0]["text"]


def recall(binary, cli, root, task):
    name, key, choices, answer = task
    values = choices.split()
    current = f"Current {name} {key}: {values[answer]}."
    retired = f"Retired {name} {key}: {values[(answer + 1) % 4]}."
    notes = [current, retired, f"{name} documentation theme: light."]
    # Vary write order, keeping both orders equally represented.
    ids = {}
    for note in notes if answer % 2 else reversed(notes):
        receipt = call(binary, root, "claude", "remember",
                       dict(text=note, cwd=str(root / "project")))
        match = re.match(r"Saved as memory #([1-9][0-9]*)\.", receipt)
        if not match:
            raise RuntimeError("Unconfirmed synthetic note")
        ids[note] = match[1]
    args = dict(view="sidebar", query=name, page=0)
    if json.loads(call(binary, root, "rho", "search_memory", args))["items"]:
        raise RuntimeError("Pending notes visible before approval")

    def update(action, note_id):
        subprocess.run([cli, "memory", action, note_id], cwd=root / "project",
                       env=dict(HOME=str(root), MEMORYWHALE_DATA_DIR=str(root)),
                       check=True, timeout=30, capture_output=True)

    def search():
        page = json.loads(call(binary, root, "rho", "search_memory", args))
        snippets = [item["snippet"] for item in page["items"]]
        if any(text not in notes for text in snippets):
            raise RuntimeError("Unexpected snippet. Refusing to send to the model.")
        return snippets

    for note_id in ids.values():
        update("approve", note_id)
    snippets = search()
    update("stale", ids[retired])
    curated = search()
    if retired in curated:
        raise RuntimeError("Retired note still visible after marking stale")
    return dict(snippets=snippets, retrieved=current in snippets, retired_visible=retired in snippets,
                curated_snippets=curated, curated_retrieved=current in curated)


def prompt(task, snippets):
    name, key, choices, _ = task
    options = " ".join(f"{letter}. {value}" for letter, value in zip(LETTERS, choices.split()))
    context = "\n".join(snippets) or "(none)"
    return (f"Project notes:\n{context}\nWhich {key} does {name} currently use?\n"
            f"{options}\nReply with one letter only (A, B, C or D).")


def verify_local_model(model, port):
    conn = HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        conn.request("GET", "/api/tags")
        response = conn.getresponse()
        if response.status != 200:
            raise RuntimeError(f"Local Ollama returned HTTP {response.status}")
        entries = json.loads(response.read())["models"]
    finally:
        conn.close()
    for item in entries:
        if (model == item.get("name") and not item.get("remote_host")
                and not item.get("remote_model") and not model.endswith((":cloud", "-cloud"))):
            return
    raise RuntimeError("Specify the exact tag of an installed local model")


def generate(text, port, model):
    # Loopback only, no proxy, automatic redirects, model downloads or shell.
    conn = HTTPConnection("127.0.0.1", port, timeout=90)
    start = monotonic()
    try:
        payload = dict(model=model, prompt=text, stream=False,
                       options=dict(seed=42, temperature=0, num_predict=8))
        conn.request("POST", "/api/generate", json.dumps(payload), {"Content-Type": "application/json"})
        response = conn.getresponse()
        if response.status != 200:
            raise RuntimeError(f"Local Ollama returned HTTP {response.status}")
        data = json.loads(response.read())
    finally:
        conn.close()
    return dict(answer=data["response"].strip(), seconds=round(monotonic() - start, 3),
                input_tokens=data.get("prompt_eval_count"), output_tokens=data.get("eval_count"))


def run(binary, cli, inference=None, model=MODEL):
    summary = dict(tasks=len(TASKS), retrieved=0, retired_visible=0, curated_retrieved=0)
    scores = dict.fromkeys(MODES, 0)
    invalid = dict.fromkeys(MODES, 0)
    retired_choices = dict.fromkeys(MODES, 0)
    with tempfile.TemporaryDirectory() as temp:
        for index, task in enumerate(TASKS):
            root = Path(temp).resolve() / task[0]
            root.mkdir()
            row = dict(task=task[0], **recall(binary, cli, root, task))
            for key in ("retrieved", "curated_retrieved", "retired_visible"):
                summary[key] += row[key]
            if inference:
                notes = dict(cold=[], memory=row["snippets"], curated=row["curated_snippets"])
                start = index % len(MODES)
                for mode in MODES[start:] + MODES[:start]:
                    text = prompt(task, notes[mode])
                    result = inference(text)
                    answer = result["answer"]
                    correct = answer == LETTERS[task[3]]
                    retired = answer == LETTERS[(task[3] + 1) % 4]
                    valid = len(answer) == 1 and answer in LETTERS
                    row[mode] = dict(result, chars=len(text), correct=correct,
                                     retired_choice=retired, invalid=not valid)
                    scores[mode] += correct
                    retired_choices[mode] += retired
                    invalid[mode] += not valid
            print(json.dumps(row), flush=True)
    if inference:
        summary.update(model=model, retired_choices=retired_choices, invalid=invalid, **scores)
    print(json.dumps(summary))
    return summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mw", default="mw")
    parser.add_argument("--mcp", default="mw-mcp")
    parser.add_argument("--ollama", action="store_true", help="run inference on local synthetic prompts")
    parser.add_argument("--model", default=MODEL, help="exact local Ollama model tag")
    parser.add_argument("--port", type=int, default=11434)
    args = parser.parse_args()
    path = shutil.which(args.mcp)
    cli = shutil.which(args.mw)
    if not path or not cli:
        parser.error("Supply --mw and --mcp with the paths to mw and mw-mcp")
    if args.ollama:
        verify_local_model(args.model, args.port)
    run(str(Path(path).absolute()), str(Path(cli).absolute()),
        (lambda text: generate(text, args.port, args.model)) if args.ollama else None, args.model)
