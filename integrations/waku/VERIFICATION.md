# Waku MCP integration verification

Checked **November 29, 2026**. Result: **PASS**, with MemoryWhale tools loaded
through Waku's on-demand `load_tools`. This is real Waku application/loop and
stdio MCP evidence with a scripted model, not a live-provider or
interactive-gateway certification. It replaces the September 16, 2026 record
for Waku 0.1.8, which is summarized under
[Earlier record](#earlier-record-waku-018).

## Versions and provenance

- Waku source `9d8a8529ec07fe72bbb76b4ba0e886d820d9d825`, declaring 0.1.19,
  227 commits after the earlier pin. The verifier compares installed Python
  source files with the pinned checkout.
- Python 3.12.13, macOS arm64.
- MCP SDK 2.3.0, installed as one of Waku's default dependencies.
- MemoryWhale 0.30.0 release helpers; `mw-mcp` SHA-256:
  `310b2f704ad49b754b0ecf44767388cdccb50169253840b5b975ccf4b6c3608d`.
- Waku was installed only in the task-owned virtual environment from that source.
  The Waku checkout remained clean. No upstream edit, issue, PR, or push occurred.

Primary contracts inspected in that revision:
[`mcp_client.py`](https://github.com/ShenSeanChen/waku-agent/blob/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825/waku/tools/mcp_client.py),
[`app.py`](https://github.com/ShenSeanChen/waku-agent/blob/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825/waku/app.py),
[`config.py`](https://github.com/ShenSeanChen/waku-agent/blob/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825/waku/config.py),
[`on_demand.py`](https://github.com/ShenSeanChen/waku-agent/blob/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825/waku/tools/on_demand.py), and
[`SkillLoader`](https://github.com/ShenSeanChen/waku-agent/blob/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825/waku/memory/procedural/loader.py).

## Observed outcomes

| Check | Actual evidence |
| --- | --- |
| Discovery | `Waku(...)` built its normal registry and registered all six `memorywhale_*` tools through its actual `MCPBridge`. None was shown to the model before loading. |
| On-demand load | The scripted model called `load_tools` with `memorywhale`; Waku answered that it had loaded six tools, and the next request listed them. |
| Deliberate write | `Waku.respond()` ran the real agent loop; its injected scripted model, after loading, selected `memorywhale_remember`, which returned a real save acknowledgement for note #2. |
| Review policy | A read-only SQL check confirmed note #2 had agent provenance and `approved=0`. No review configuration or approval bit was changed. |
| Fresh retrieval | A separate Python process created a new Waku instance, loaded the tools again, and dispatched `memorywhale_search_memory`; it retrieved the approved synthetic note #1 seeded through `mw remember`. The pending proposal was not exposed. |
| Disconnect | A third process used an empty MCP server array in the same test home. MemoryWhale tools disappeared, Waku still completed its turn, and both databases remained. |
| Guidance | The real skill loader found `memorywhale-debugging` for the explicit debugging trigger, but not four ordinary greeting/calendar/personal-preference prompts. |
| Basic cleanup | All three processes exited successfully, with empty stderr in the passing runs. This does not certify every long-lived bridge failure/cleanup path. |

## Findings that changed the setup

**Tools are hidden until loaded.** Run unchanged against this source, the
earlier verifier failed at discovery: the six tools were registered but absent
from the schemas sent to the model. Waku now registers every MCP server other
than its own hosted memory under an on-demand group and shows that group only
after the model calls `load_tools` with the server's name, for the rest of the
turn. The verifier now checks registration through the registry, has the
scripted model call `load_tools` when the target tool is not shown, and requires
the reply "Loaded 6 memorywhale tools". With `WAKU_TOOLS_ON_DEMAND=0`, a
separate probe saw all six tools shown without loading.

**The cold MCP import race did not recur.** Six cold starts of `Waku(...)`
without the launcher, with the SDK's bytecode caches removed before each, all
registered six tools. This source imports the SDK once before starting its
connection coroutine. The launcher is kept for 0.1.8 and is still exercised by
the verifier, where it is harmless. Six starts on one machine are not proof for
every platform.

**A saved proposal is not an approved note.** An initial expectation that the
agent's freshly saved note would immediately appear in search was incorrect.
The fixture was changed to respect the normal review boundary: explicit human
seed visible, agent proposal persisted but hidden. It does not auto-approve,
modify SQLite approval fields, or weaken `review_agent_memories`.

## Repeatable evidence

Run `scripts/verify-waku-mcp.py` as documented in the guide. Its fresh scratch
contains per-phase stdout/stderr, `result.json`, and only synthetic Waku and
MemoryWhale stores. The local runs for this record were `check-1` (unchanged verifier, failed at
discovery), `check-2`, and `check-3` (updated verifier, final skill text; passed with source-identity,
network/isolation, exact persisted content, quiet-stderr, and native
conversation-persistence checks).
These runtime artifacts, the installed environment, and the source clone are
not part of the PR. The fixture never deletes them.

The final fixture uses a sealed environment, a task-owned empty `.env` traversal
boundary, disabled dotenv loading, no credentials, and a Python audit hook
refusing network connections. Apple/calendar/GitHub/experimental integrations
and trace export are disabled. Only the selected local stdio server is configured.
The scripted client uses Waku's existing injection seam; neither MCP dispatch
nor persistence is mocked.

Six dependency-free asset/launcher/verifier checks run in MemoryWhale CI through
`scripts/test-waku-integration.py`. The optional native Waku scenario is run
separately; a passing asset check alone is not a native integration pass.

## Not demonstrated

No claim is made about live LLM judgment, every SDK or Waku release, interactive
CLI/dashboard behavior, remote HTTP/OAuth, Windows, hosted Waku Memory, or
automatic execution capture. Whether a live model decides to call `load_tools`
unprompted was not tested. All six tools were registered; the scenario
specifically dispatched `remember` and `search_memory`. Other tool behavior is
covered by MemoryWhale's own tests, not falsely counted as Waku-specific calls.
The skill does not enforce consent or confidentiality, and native Waku memory
remains a distinct system.

## Earlier record: Waku 0.1.8

Checked September 16, 2026 against Waku source
`4c19b28366df60c4c812e48851d19857cfb27398` with MCP SDK 2.1.0 and 2.2.0. That
source showed MCP tools to the model without loading, and its cold start hit an
SDK import race that the launcher's preload avoided. The full record is in this
file's git history.
