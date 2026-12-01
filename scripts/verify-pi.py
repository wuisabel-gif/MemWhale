#!/usr/bin/env python3
"""Real Pi + the MemoryWhale Pi extension and MCP server, with a local mock model.

Starts an OpenAI-compatible mock server on 127.0.0.1 that tells Pi which tool
to call in each run, and runs unmodified `pi -p`:

- a passing and a failing bash command, which MemoryWhale must record with
  their exit codes;
- a command that a saved lesson names, which must be stopped before it runs,
  with the lesson given to the model as the reason;
- after `pi mcp add memorywhale -- mw-mcp`, a memory search through Pi's
  default `codemode` exposure and through `direct` exposure, which must return
  the saved note to the model.

Optional `--stuck-helper` adds one more run: a 60-second stand-in for
`mw-remember` is placed first on PATH. Pi must finish in a few seconds,
the command must still run, and nothing is recorded.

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
import time

REPO = Path(__file__).resolve().parents[1]
EXTENSION = REPO / 'integrations/pi/extension/memorywhale.ts'
TOOLS = {'recent_errors', 'search_memory', 'get_context', 'remember', 'similar_failures', 'stats'}
LESSON = 'when `git push --force`: PI_MEMORYWHALE_LESSON main is protected here.'
STOPPED = 'touch pi-stop-marker; echo git push --force'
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
    call = None  # (tool name, arguments) the model asks for in this run
    declared = []  # tool names Pi declared to the model in this run
    tool_reply = ''  # what Pi sent back as the tool result
    requests = 0
    dump = None

    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get('content-length', 0))) or b'{}')
        ran = any(m.get('role') == 'tool' for m in body.get('messages', []))
        Mock.requests += 1
        Mock.declared = [t.get('function', {}).get('name') for t in body.get('tools', [])]
        (Mock.dump / f'request-{Mock.requests}.json').write_text(json.dumps(body, indent=1))
        if ran:
            Mock.tool_reply = json.dumps([m.get('content') for m in body['messages'] if m.get('role') == 'tool'])
            deltas = [{'role': 'assistant', 'content': 'MOCK_TURN_COMPLETE'}]
            finish = 'stop'
        else:
            deltas = [{'role': 'assistant', 'tool_calls': [{'index': 0, 'id': 'call_mock_1', 'type': 'function',
                'function': {'name': Mock.call[0], 'arguments': json.dumps(Mock.call[1])}}]}]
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
    p.add_argument('--timeout', type=int, default=120, help='seconds allowed per pi run')
    p.add_argument('--stuck-helper', action='store_true',
                   help='also check that a stuck mw-remember is given up on')
    a = p.parse_args()
    root = a.scratch.resolve()
    require(all((a.bin_dir / name).is_file() for name in ['mw', 'mw-remember', 'mw-mcp']),
            'build mw, mw-remember, and mw-mcp first')
    node = shutil.which('node')
    require(node, 'node is required to run pi')
    root.mkdir(parents=True, mode=0o700, exist_ok=False)
    for folder in ['home', 'agent', 'store', 'work', 'tmp']:
        (root / folder).mkdir(mode=0o700)
    (root / 'requests').mkdir()
    Mock.dump = root / 'requests'
    server = ThreadingHTTPServer(('127.0.0.1', 0), Mock)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    (root / 'provider.js').write_text(PROVIDER % server.server_port)
    env = {'HOME': str(root / 'home'), 'PI_CODING_AGENT_DIR': str(root / 'agent'), 'TMPDIR': str(root / 'tmp'),
        'PI_OFFLINE': '1', 'MEMORYWHALE_DATA_DIR': str(root / 'store'),
        'PATH': os.pathsep.join([str(a.bin_dir.resolve()), str(Path(node).parent), '/usr/bin', '/bin'])}
    subprocess.run([str((a.bin_dir / 'mw').resolve()), 'remember', LESSON], cwd=root / 'work', env=env,
                   capture_output=True, check=True, timeout=15)
    def run_pi(index, call, *flags, run_env=None):
        Mock.call, Mock.tool_reply, Mock.declared = call, '', []
        argv = [str(a.pi.resolve()), '-p', 'Run the command.', '--provider', 'mock',
            '--model', 'mock-chat', '--no-session', '--no-skills',
            '--no-context-files', '-e', str(root / 'provider.js'), '-e', str(EXTENSION), *flags]
        try:
            # Print mode reads piped stdin as part of the prompt, and waits on an open one.
            result = subprocess.run(argv, cwd=root / 'work', env=run_env or env, stdin=subprocess.DEVNULL,
                                    capture_output=True, text=True, timeout=a.timeout)
        except subprocess.TimeoutExpired as stuck:
            for name, data in [('stdout', stuck.stdout), ('stderr', stuck.stderr)]:
                (root / f'run-{index}.{name}').write_bytes(data or b'')
            raise RuntimeError(f'pi run {index} did not finish in {a.timeout}s after {Mock.requests} model '
                               f'request(s); inspect run-{index}.stdout/.stderr') from None
        (root / f'run-{index}.stdout').write_text(result.stdout)
        (root / f'run-{index}.stderr').write_text(result.stderr)
        require(result.returncode == 0 and 'MOCK_TURN_COMPLETE' in result.stdout,
                f'pi run {index} did not complete; inspect run-{index}.stdout/.stderr')

    def pi_mcp(*args):
        return subprocess.run([str(a.pi.resolve()), 'mcp', *args], cwd=root / 'work', env=env,
                              stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=a.timeout)

    for index, command in enumerate([c for c, _ in COMMANDS] + [STOPPED]):
        run_pi(index, ('bash', {'command': command}), '--no-extensions')
    stop_reply = Mock.tool_reply

    # Memory access: add mw-mcp with Pi's own command, then have the model
    # reach a MemoryWhale tool both ways Pi offers.
    query = {'query': 'PI_MEMORYWHALE_LESSON'}
    script = 'return await tools.mcp__memorywhale__search_memory(' + json.dumps(query) + ');'
    reached = {}
    for index, (exposure, call) in enumerate([('codemode', ('codemode', {'code': script})),
                                              ('direct', ('mcp__memorywhale__search_memory', query))], start=3):
        added = pi_mcp('add', 'memorywhale', '--exposure', exposure, '--env',
                       'MEMORYWHALE_DATA_DIR=' + str(root / 'store'), '--', str((a.bin_dir / 'mw-mcp').resolve()))
        require(added.returncode == 0, 'pi mcp add failed: ' + added.stderr)
        listed = pi_mcp('list', '--json')
        require(listed.returncode == 0, 'pi mcp list reports a problem: ' + listed.stdout + listed.stderr)
        server_entry = json.loads(listed.stdout)['servers'][0]
        require(server_entry['state'] == 'connected' and server_entry['exposure'] == exposure
                and set(server_entry['tools']) == TOOLS, 'unexpected pi mcp list entry: ' + listed.stdout)
        run_pi(index, call)
        require(call[0] in Mock.declared, f'{call[0]} was not declared to the model: {Mock.declared}')
        require('PI_MEMORYWHALE_LESSON' in Mock.tool_reply and 'note #1' in Mock.tool_reply,
                f'the saved note did not reach the model through {exposure}: ' + Mock.tool_reply)
        reached[exposure] = sorted(name for name in Mock.declared if name.startswith('mcp__'))
    removed = pi_mcp('remove', 'memorywhale')
    require(removed.returncode == 0 and json.loads(pi_mcp('list', '--json').stdout)['servers'] == [],
            'pi mcp remove left the server configured: ' + removed.stdout + removed.stderr)
    require(reached['codemode'] == [] and reached['direct'] == sorted('mcp__memorywhale__' + t for t in TOOLS),
            'tools declared to the model do not match the exposure: ' + json.dumps(reached))
    stuck_elapsed = None
    if a.stuck_helper:
        helper_dir = root / 'stuck-helper'
        helper_dir.mkdir(mode=0o700)
        helper = helper_dir / 'mw-remember'
        helper.write_text('#!/bin/sh\nsleep 60\n')
        helper.chmod(0o755)
        stuck_env = dict(env)
        stuck_env['PATH'] = os.pathsep.join([str(helper_dir), env['PATH']])
        started = time.monotonic()
        run_pi(5, ('bash', {'command': 'echo PI_MEMORYWHALE_STUCK'}), '--no-extensions', run_env=stuck_env)
        stuck_elapsed = time.monotonic() - started
        require(stuck_elapsed < 15,
                f'stuck-helper run took {stuck_elapsed:.1f}s; expected under 15s')
        require('PI_MEMORYWHALE_STUCK' in Mock.tool_reply,
                'stuck-helper blocked the command or dropped its output: ' + Mock.tool_reply)
    server.shutdown()
    require(not (root / 'work/pi-stop-marker').exists(), 'the command a lesson names ran anyway')
    require('PI_MEMORYWHALE_LESSON' in stop_reply, 'the model was not given the lesson: ' + stop_reply)
    with sqlite3.connect(f'file:{root / "store/memorywhale.sqlite3"}?mode=ro', uri=True) as conn:
        rows = conn.execute("SELECT argv_json, exit_code, stdout, stderr, cwd FROM command_runs "
                            "WHERE agent = 'pi' ORDER BY id").fetchall()
    require(len(rows) == len(COMMANDS),
            ('stuck-helper recorded a command; ' if a.stuck_helper else '')
            + f'expected {len(COMMANDS)} captured commands, found {len(rows)}')
    for (argv, code, out, err, cwd), (command, expected) in zip(rows, COMMANDS):
        require(json.loads(argv) == [command] and code == expected, f'wrong command or exit code: {argv} {code}')
        require(Path(cwd).resolve() == (root / 'work').resolve(), 'wrong working directory: ' + str(cwd))
    require('PI_MEMORYWHALE_OK' in rows[0][2] and 'PI_MEMORYWHALE_BOOM' in rows[1][3], 'output was not captured')
    version = subprocess.run([str(a.pi.resolve()), '--version'], env=env, capture_output=True, text=True).stdout.strip()
    report = {'status': 'PASS', 'pi_version': version, 'captured': [
        {'command': json.loads(r[0])[0], 'exit_code': r[1]} for r in rows],
        'stopped_before_running': STOPPED, 'reason_given_to_model': stop_reply,
        'mcp_tools_declared_by_exposure': reached}
    if a.stuck_helper:
        report['stuck_helper'] = {'elapsed_seconds': round(stuck_elapsed, 3), 'recorded': False}
    (root / 'result.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
