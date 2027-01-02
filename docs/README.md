# MemoryWhale documentation

The repository documentation is organized by the question a reader is asking.

## Concepts: what does MemoryWhale mean?

- [Developer memory](concepts/README.md)
- [Capture](concepts/capture.md)
- [Memory](concepts/memory.md)
- [Use cases](concepts/use-cases.md)
- [Retrieval](concepts/retrieval.md)

## Guides: how do I accomplish a task?

- [Getting started](guides/getting-started.md)
- [Capture terminal work](guides/terminal-capture.md)
- [Teach the prompt editor a video term](guides/video-vocabulary.md)
- [See it in the desktop app](guides/desktop.md)
- [Debug with previous evidence](guides/debugging.md)
- [Connect a coding agent](guides/agent-memory.md)
- [Use memory with a response-style skill](guides/response-style-skills.md) — live Rho verification; Claude example separately pending
- [Hand off memory between agents](guides/cross-agent-handoff.md)
- [Move memory between machines](guides/multi-machine.md)
- [Share what you know with every agent](guides/knowledge-memory.md)

## Reference: what is the exact interface?

- [Portable client setup and local skills](reference/portable-integrations.md)
- [CLI and helper binaries](reference/cli.md)
- [Local JSON API](reference/api.md)
- [Memory compaction](reference/compaction.md)
- [Memory pet](reference/pet.md)
- [MCP tools](reference/mcp.md)
- [Project playbook](reference/playbook.md)
- [Lesson evidence](reference/lesson-evidence.md)
- [Configuration](reference/configuration.md)
- [Storage](reference/storage.md)
- [Environment variables](reference/environment-variables.md)

## Design and policy

- [Architecture](architecture.md)
- [ADR 0001: opt-in knowledge memory](adr/0001-knowledge-memory.md): accepted, shipped in 0.30.0; with its original [repository map](project/knowledge-memory-repo-map.md)
- [ADR 0002: a project playbook at task start](adr/0002-project-playbook.md): proposed, partly built
- [Information-flow security constitution](information-flow-policy.md) — design policy; enforcement is not implemented
- [Rho 2.10.0 compatibility verification](research/rho-2.10-compatibility.md) — live results, privacy boundary, and capture limits
- [Security and local threat model](SECURITY.md)
- [Limitations](limitations.md)
- [Integration matrix and client guides](../integrations/README.md)
- [Waku Agent MCP integration](../integrations/waku/README.md) — native-loop verification with a scripted model; no automatic capture
- [Kimi Code CLI integration](../integrations/kimi-code/README.md) — MCP transport verified; native client call pending
- [Second-Opinion PR review](../integrations/second-opinion/README.md) — GitHub Action only; does not read the local store
- [Antigravity CLI compatibility research](research/antigravity-cli.md) — documentation assessment, not a verified integration

## Project: principles and operations

- [Ecosystem](ECOSYSTEM.md): how Delphin, ContextGC, Joule, and MemoryWhale fit together
- [Constitution](project/CONSTITUTION.md), [Philosophy](project/PHILOSOPHY.md), and [Vision](project/VISION.md)
- [Standard operating procedure](project/SOP.md), [Jetson testing](project/JETSON_TESTING.md), and [Setup and troubleshooting](project/DEBUG.md)
- [Maintainer handoff notes](project/HANDOFF.md) and [Releasing](project/RELEASING.md)
- [Translated READMEs](i18n/): Arabic, German, Spanish, French, Japanese, Korean, Brazilian Portuguese, Simplified and Traditional Chinese

The root README is the product landing page. `docs/` explains how MemoryWhale
works, `integrations/` explains how external tools connect, `crates/` contains
the Rust implementation, and `benchmarks/` records how retrieval is measured.
