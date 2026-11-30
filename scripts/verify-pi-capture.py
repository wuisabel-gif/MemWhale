#!/usr/bin/env python3
"""Real Pi + the MemoryWhale Pi extension, with a local mock model.

Starts an OpenAI-compatible mock server on 127.0.0.1 that tells Pi to run one
bash command per run, runs unmodified `pi -p` twice (a passing and a failing
command), and checks that MemoryWhale recorded both with their exit codes.
Creates a NEW scratch directory; touches no real Pi config or store.
"""
import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import threading

REPO = Path(__file__).resolve().parents[1]
EXTENSION = REPO / 'integrations/pi/extension/memorywhale.ts'
COMMANDS = [('echo PI_MEMORYWHALE_OK', 0), ('echo PI_MEMORYWHALE_BOOM >&2; exit 3', 3)]
PROVIDER = '''export default function (pi) {
  pi.registerProvider("mock", {
    name: "Local mock", baseUrl: "http://127.0.0.1:%d/v1", apiKey: "local-mock",
    api: "openai-completions",
    models: [{ type: "chat", id: "mock-chat", name: "Mock", reasoning: false, input: ["text"],
      cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 }, contextWindow: 128000, maxTokens: 4096 }],
  });
}
'''


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


class Mock(BaseHTTPRequestHandler):
    command = None  # set per run

    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get('content-length', 0))) or b'{}')
        ran = any(m.get('role') == 'tool' for m in body.get('messages', []))
        if ran:
            deltas = [{'role': 'assistant', 'content': 'MOCK_TURN_COMPLETE'}]
            finish = 'stop'
        else:
            deltas = [{'role': 'assistant', 'tool_calls': [{'index': 0, 'id': 'call_mock_1', 'type': 'function',
                'function': {'name': 'bash', 'arguments': json.dumps({'command': Mock.command})}}]}]
            finish = 'tool_calls'
        chunk = lambda delta, reason: {'id': 'mock', 'object': 'chat.completion.chunk', 'created': 0,
            'model': 'mock-chat', 'choices': [{'index': 0, 'delta': delta, 'finish_reason': reason}]}
        events = [chunk(d, None) for d in deltas] + [chunk({}, finish)]
        usage = dict(events[-1], choices=[], usage={'prompt_tokens': 0, 'completion_tokens': 0, 'total_tokens': 0})
        self.send_response(200)
        self.send_header('content-type', 'text/event-stream')
        self.end_headers()
        for event in events + [usage]:
            self.wfile.write(b'data: ' + json.dumps(event).encode() + b'\n\n')
        self.wfile.write(b'data: [DONE]\n\n')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--pi', type=Path, required=True, help='the pi executable')
    p.add_argument('--bin-dir', type=Path, required=True, help='folder holding mw-remember')
    p.add_argument('--scratch', type=Path, required=True)
    a = p.parse_args()
    root = a.scratch.resolve()
    require((a.bin_dir / 'mw-remember').is_file(), 'build mw-remember first')
    node = shutil.which('node')
    require(node, 'node is required to run pi')
    root.mkdir(parents=True, mode=0o700, exist_ok=False)
    for folder in ['home', 'agent', 'store', 'work', 'tmp']:
        (root / folder).mkdir(mode=0o700)
    server = ThreadingHTTPServer(('127.0.0.1', 0), Mock)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    (root / 'provider.js').write_text(PROVIDER % server.server_port)
    env = {'HOME': str(root / 'home'), 'PI_CODING_AGENT_DIR': str(root / 'agent'), 'TMPDIR': str(root / 'tmp'),
        'PI_OFFLINE': '1', 'MEMORYWHALE_DATA_DIR': str(root / 'store'),
        'PATH': os.pathsep.join([str(a.bin_dir.resolve()), str(Path(node).parent), '/usr/bin', '/bin'])}
    for index, (command, _) in enumerate(COMMANDS):
        Mock.command = command
        result = subprocess.run([str(a.pi.resolve()), '-p', 'Run the command.', '--provider', 'mock',
            '--model', 'mock-chat', '--no-session', '--no-extensions', '--no-mcp', '--no-skills',
            '--no-context-files', '-e', str(root / 'provider.js'), '-e', str(EXTENSION)],
            cwd=root / 'work', env=env, capture_output=True, text=True, timeout=120)
        (root / f'run-{index}.stdout').write_text(result.stdout)
        (root / f'run-{index}.stderr').write_text(result.stderr)
        require(result.returncode == 0 and 'MOCK_TURN_COMPLETE' in result.stdout,
                f'pi run {index} did not complete; inspect run-{index}.stdout/.stderr')
    server.shutdown()
    with sqlite3.connect(f'file:{root / "store/memorywhale.sqlite3"}?mode=ro', uri=True) as conn:
        rows = conn.execute("SELECT argv_json, exit_code, stdout, stderr, cwd FROM command_runs "
                            "WHERE agent = 'pi' ORDER BY id").fetchall()
    require(len(rows) == len(COMMANDS), f'expected {len(COMMANDS)} captured commands, found {len(rows)}')
    for (argv, code, out, err, cwd), (command, expected) in zip(rows, COMMANDS):
        require(json.loads(argv) == [command] and code == expected, f'wrong command or exit code: {argv} {code}')
        require(Path(cwd).resolve() == (root / 'work').resolve(), 'wrong working directory: ' + str(cwd))
    require('PI_MEMORYWHALE_OK' in rows[0][2] and 'PI_MEMORYWHALE_BOOM' in rows[1][3], 'output was not captured')
    version = subprocess.run([str(a.pi.resolve()), '--version'], env=env, capture_output=True, text=True).stdout.strip()
    report = {'status': 'PASS', 'pi_version': version, 'captured': [
        {'command': json.loads(r[0])[0], 'exit_code': r[1]} for r in rows]}
    (root / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
