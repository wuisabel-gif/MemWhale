// Sample data for the browser preview (`npm run dev` without the desktop
// shell). Nothing here touches a real store.
import type { Knowledge, Lesson, Overview, RecallEvent, Run, RunDetail, SearchFilters, SearchHit } from "./types";

const minutesAgo = (m: number) => new Date(Date.now() - m * 60_000).toISOString();

const runs: Run[] = [
  { id: 412, command: "cargo build --release", cwd: "/Users/you/code/robot-arm", agent: "claude", exit_code: 101, created_at: minutesAgo(9), notes: "" },
  { id: 411, command: "git status --short", cwd: "/Users/you/code/robot-arm", agent: "claude", exit_code: 0, created_at: minutesAgo(11), notes: "" },
  { id: 405, command: "npm test", cwd: "/Users/you/code/site", agent: "codex", exit_code: 1, created_at: minutesAgo(52), notes: "" },
  { id: 404, command: "npm ci", cwd: "/Users/you/code/site", agent: "codex", exit_code: 0, created_at: minutesAgo(55), notes: "" },
  { id: 398, command: "python3 -m pytest tests/test_planner.py", cwd: "/Users/you/code/robot-arm", agent: "cursor", exit_code: 2, created_at: minutesAgo(190), notes: "" },
  { id: 377, command: "xcode-select --install", cwd: "/Users/you/code/robot-arm", agent: "terminal", exit_code: 0, created_at: minutesAgo(1500), notes: "project:robot-arm linker needs the Command Line Tools" },
  { id: 376, command: "cargo build --release", cwd: "/Users/you/code/robot-arm", agent: "terminal", exit_code: 101, created_at: minutesAgo(1504), notes: "" },
  { id: 350, command: "docker compose up -d db", cwd: "/Users/you/code/api", agent: "claude", exit_code: 0, created_at: minutesAgo(2900), notes: "" }
];

const output: Record<number, Pick<RunDetail, "stdout" | "stderr">> = {
  412: { stdout: "   Compiling arm-control v0.4.0", stderr: "error: linker `cc` not found\n  |\n  = note: No such file or directory (os error 2)\n\nerror: could not compile `arm-control` (bin \"arm\") due to 1 previous error" },
  405: { stdout: "FAIL tests/nav.test.ts\n  ● menu › opens on click", stderr: "Expected: true\nReceived: false" },
  398: { stdout: "", stderr: "ModuleNotFoundError: No module named 'numpy'" },
  376: { stdout: "", stderr: "error: linker `cc` not found" }
};

const events: RecallEvent[] = [
  { id: 31, kind: "note", at: minutesAgo(9), agent: "claude", cwd: "/Users/you/code/robot-arm", command: "cargo build --release", stem: "cargo build", text: "MemoryWhale: `cargo build` failed here before (linker `cc` not found); seen 2 times; worked 1 of 1 times, run in a terminal yesterday, possible fix: xcode-select --install", outcome: "followed, worked" },
  { id: 30, kind: "warning", at: minutesAgo(48), agent: "codex", cwd: "/Users/you/code/site", command: "npm test", stem: "npm test", text: "MemoryWhale: `npm test` failed in this directory 4 min ago and has not passed since. Lesson: run npm ci after switching branches.", outcome: "then passed" },
  { id: 27, kind: "note", at: minutesAgo(190), agent: "cursor", cwd: "/Users/you/code/robot-arm", command: "python3 -m pytest tests/test_planner.py", stem: "python3 -m pytest", text: "MemoryWhale: seen 3 times; worked 2 of 3 times, last run by claude 2 days ago, confirmed fix: python3 -m pip install -r requirements.txt", outcome: "not followed" }
];

let lessons: Lesson[] = [
  { id: 9, status: "active", revision: "9", observations: { helpful: 2, doubted: 0, worked: 3, failed: 0, quoted: 4, delivered: 7 }, label: "On this Mac, cargo build needs `xcode-select --install` before the first build.", created_at: minutesAgo(1490), approved: true, provenance: "you, yesterday", evidence: "trusted: helpful 2, worked 3" },
  { id: 8, status: "active", revision: "8", proposed_by: "codex", label: "The site tests need `npm ci` after switching branches; stale node_modules fail the nav test.", created_at: minutesAgo(4000), approved: true, provenance: "codex, 3 days ago", evidence: "thin: helpful 1" },
  { id: 7, status: "active", revision: "7", proposed_by: "claude", label: "docker compose needs the db service up before the API tests run.", created_at: minutesAgo(9000), approved: false, provenance: "claude, 6 days ago (pending review)", evidence: "no evidence" }
];

const overview = (): Overview => ({
  commands: 1284,
  failures: 97,
  sessions: 12,
  lessons: lessons.length,
  pending_lessons: lessons.filter((l) => !l.approved && l.status === "active").length,
  agents: [["claude", 842], ["terminal", 301], ["codex", 96], ["cursor", 45]],
  recall: { shown: 14, followed: 6, worked: 5, warnings: 4, warned_then_passed: 3 },
  store: "/Users/you/Library/Application Support/MemoryWhale/memorywhale.sqlite3"
});

function search(query: string, filters: SearchFilters = {}, limit = 20): SearchHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const texts = [
    ...runs.map((r) => ({ source: "command" as const, row_id: r.id, text: `${r.command}\n${output[r.id]?.stderr ?? ""}`.trim(), at: r.created_at, agent: r.agent })),
    ...lessons.filter((l) => l.approved && l.status === "active").map((l) => ({ source: "note" as const, row_id: l.id, text: l.label, at: l.created_at, agent: "terminal" as const }))
  ];
  return texts
    .map((t, i) => ({ ...t, hits: words.filter((w) => t.text.toLowerCase().includes(w)).length, i }))
    .filter((t) => {
      if (!t.hits || (filters.agent && filters.agent !== t.agent) || (filters.source && filters.source !== t.source)) return false;
      const date = new Date(t.at);
      const day = [date.getFullYear(), date.getMonth() + 1, date.getDate()].map(n => String(n).padStart(2, "0")).join("-");
      return (!filters.from || day >= filters.from) && (!filters.through || day <= filters.through);
    })
    .sort((a, b) => b.hits - a.hits)
    .slice(0, limit)
    .map((t) => {
      const score = Math.round((60 * t.hits) / words.length + 30);
      return {
        id: t.i,
        source: t.source,
        row_id: t.row_id,
        text: t.text,
        score,
        reasons: [`matched ${t.hits} of ${words.length} words`, t.source === "note" ? "saved lesson" : "recent"],
        signals: [
          { name: "lexical", score: score / 100, applicable: true, detail: `${t.hits}/${words.length} query words` },
          { name: "recency", score: 0.7, applicable: true, detail: "within the last week" },
          { name: "semantic", score: 0, applicable: false, detail: "Ollama not running" }
        ],
        created_at: t.at,
        agent: t.agent
      };
    });
}

let knowledge: Knowledge[] = [
  { id: 3, text: "I prefer small pull requests, one per task", kind: "preference", project: null, sensitivity: "sensitive", status: "proposed", platform: "claude_code" },
  { id: 2, text: "We decided to keep the planner in Rust", kind: "decision", project: "robot-arm", sensitivity: "sensitive", status: "proposed", platform: "chatgpt" },
  { id: 1, text: "Never use em dashes in documentation", kind: "preference", project: null, sensitivity: "internal", status: "approved", platform: "codex" }
];

export async function mockCall<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const result = ((): unknown => {
    switch (command) {
      case "overview":
        return overview();
      case "recall_history":
        return events.slice(0, Number(args.limit ?? 100));
      case "list_runs": {
        const q = String(args.query ?? "").toLowerCase();
        return runs
          .filter((r) => !args.failuresOnly || r.exit_code !== 0)
          .filter((r) => `${r.command} ${r.cwd} ${output[r.id]?.stderr ?? ""}`.toLowerCase().includes(q))
          .slice(0, Number(args.limit ?? 200));
      }
      case "run_detail": {
        const run = runs.find((r) => r.id === args.id);
        if (!run) throw new Error("command run not found");
        const next = runs.filter((r) => r.id > run.id && r.cwd === run.cwd).reverse().slice(0, 5);
        return { run, stdout: output[run.id]?.stdout ?? "", stderr: output[run.id]?.stderr ?? "", next };
      }
      case "search":
        return search(String(args.query ?? ""), args.filters as SearchFilters | undefined, Number(args.limit ?? 20));
      case "list_lessons":
        return args.pendingOnly ? lessons.filter((l) => !l.approved && l.status === "active") : lessons;
      case "retire_lesson":
        lessons = lessons.map((l) => l.id === args.id ? { ...l, status: "stale" } : l);
        return null;
      case "correct_lesson":
      case "add_lesson": {
        if (command === "correct_lesson") {
          lessons = lessons.map((l) => l.id === args.id ? { ...l, status: "superseded" } : l);
        }
        const id = Math.max(0, ...lessons.map((l) => l.id)) + 1;
        lessons = [{ id, revision: String(id), status: "active" as const, label: String(args.text), created_at: new Date().toISOString(), approved: true, provenance: "you, just now", evidence: "no evidence" }, ...lessons];
        return id;
      }
      case "approve_lesson":
        lessons = lessons.map((l) => (l.id === args.id ? { ...l, approved: true, provenance: l.provenance.replace(" (pending review)", "") } : l));
        return null;
      case "delete_lesson":
        lessons = lessons.filter((l) => l.id !== args.id);
        return null;
      case "knowledge_list":
        return knowledge.filter((k) => k.status === args.status);
      case "knowledge_import":
        return { files: 216, messages: 7113, proposed: 0, already_known: knowledge.length, export_found: false };
      case "knowledge_decide":
        knowledge = knowledge.map((k) =>
          k.id !== args.id
            ? k
            : args.decision === "reject"
              ? { ...k, status: "rejected" }
              : { ...k, status: "approved", sensitivity: args.decision === "keep" ? "sensitive" : "internal" }
        );
        return null;
      case "knowledge_decide_all":
        knowledge = knowledge.map((k) => (k.status === "proposed" ? { ...k, status: "rejected" } : k));
        return null;
      case "knowledge_delete":
        knowledge = knowledge.filter((k) => k.id !== args.id);
        return null;
      case "knowledge_pack":
        return knowledge
          .filter((k) => k.status === "approved" && k.sensitivity !== "sensitive")
          .map((k) => `- "${k.text}"`)
          .join("\n");
      default:
        throw new Error(`unknown command ${command}`);
    }
  })();
  return result as T;
}
