import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockCall } from "./mock";
import App from "./App";
import { RunDrawer } from "./components/RunDrawer";
import { RecallPage } from "./pages/Recall";
import { goTo, noRuns, overview, respond } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { RecallEvent, Run, SearchHit } from "./types";

const minutesAgo = (m: number) => new Date(Date.now() - m * 60_000).toISOString();

const failedRun: Run = {
  id: 412,
  command: "cargo build --release",
  cwd: "/Users/ada/code/robot-arm",
  agent: "claude",
  exit_code: 101,
  created_at: minutesAgo(9),
  notes: "project:robot-arm"
};

const nextRun: Run = {
  id: 413,
  command: "git status --short",
  cwd: "/Users/ada/code/robot-arm",
  agent: "claude",
  exit_code: 0,
  created_at: minutesAgo(8),
  notes: ""
};

const commandHit: SearchHit = {
  id: 1,
  source: "command",
  row_id: 412,
  text: "cargo build --release\nerror: linker `cc` not found",
  score: 88,
  reasons: ["matched 1 of 1 words"],
  signals: [
    { name: "lexical", score: 0.88, applicable: true, detail: "1/1 query words" },
    { name: "recency", score: 0.7, applicable: true, detail: "within the last week" },
    { name: "semantic", score: 0, applicable: false, detail: "Ollama not running" }
  ],
  created_at: minutesAgo(9),
  agent: "claude"
};

const noteHit: SearchHit = {
  id: 2,
  source: "note",
  row_id: 9,
  text: "On this Mac, cargo build needs `xcode-select --install` before the first build.",
  score: 72,
  reasons: ["matched 1 of 1 words", "saved lesson"],
  signals: [{ name: "lexical", score: 0.72, applicable: true, detail: "1/1 query words" }],
  created_at: minutesAgo(1500),
  agent: "terminal"
};

const runDetail = { run: failedRun, stdout: "   Compiling arm-control v0.4.0", stderr: "error: linker `cc` not found", next: [nextRun] };

const warning: RecallEvent = {
  id: 30,
  kind: "warning",
  at: minutesAgo(1),
  agent: "codex",
  cwd: "/Users/ada/code/site",
  command: "npm test",
  stem: "npm test",
  text: "MemoryWhale: `npm test` failed in this directory 4 min ago and has not passed since. Lesson: run npm ci after switching branches.",
  outcome: "then passed"
};

const note: RecallEvent = {
  id: 31,
  kind: "note",
  at: minutesAgo(3),
  agent: "claude",
  cwd: "/Users/ada/code/robot-arm",
  command: "cargo build --release",
  stem: "cargo build",
  text: "MemoryWhale: seen 2 times; worked 1 of 1 times.",
  outcome: "followed, worked"
};

const searchField = () => screen.getByPlaceholderText(/linker cc not found/);

beforeEach(() => {
  invoke.mockReset();
});

// Vitest globals are off, so @testing-library/react does not auto-clean the
// document between tests.
afterEach(cleanup);

describe("Search page", () => {
  it("combines filters, rejects reversed dates and resets without losing the query", async () => {
    const user = userEvent.setup();
    respond({ overview, recall_history: [], list_runs: noRuns, search: [] });
    render(<App />);
    goTo("Search");
    await user.selectOptions(screen.getByLabelText("Agent"), "codex");
    await user.selectOptions(screen.getByLabelText("Source"), "command");
    fireEvent.change(screen.getByLabelText("From"), { target: { value: "2026-03-08" } });
    fireEvent.change(screen.getByLabelText("Through"), { target: { value: "2026-03-07" } });
    await user.type(searchField(), "npm");
    expect(screen.getByRole("alert").textContent).toMatch(/start date/i);
    expect(invoke).not.toHaveBeenCalledWith("search", expect.anything());
    fireEvent.change(screen.getByLabelText("Through"), { target: { value: "2026-03-08" } });
    expect(await screen.findByText(/Nothing matches/)).toBeTruthy();
    expect(invoke).toHaveBeenLastCalledWith("search", {
      query: "npm", limit: 20, filters: { agent: "codex", source: "command", from: "2026-03-08", through: "2026-03-08" }
    });
    await user.click(screen.getByRole("button", { name: "Reset filters" }));
    await waitFor(() => expect(invoke).toHaveBeenLastCalledWith("search", { query: "npm", limit: 20 }));
  });

  it("keeps announcing a pending search when an older request finishes first", async () => {
    const user = userEvent.setup();
    const pending = new Map<string, (hits: SearchHit[]) => void>();
    invoke.mockImplementation((command: string, args?: { query?: string }) => {
      if (command === "overview") return Promise.resolve(overview);
      if (command === "list_runs") return Promise.resolve(noRuns);
      if (command === "recall_history") return Promise.resolve([]);
      if (command === "search" && args?.query) {
        const query = args.query;
        return new Promise<SearchHit[]>((resolve) => pending.set(query, resolve));
      }
      return Promise.reject(new Error(command));
    });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "  ");
    expect(screen.getByText(/Ask your memory/)).toBeTruthy();
    expect(screen.queryByText(/Searching/)).toBeNull();
    await user.clear(searchField());
    await user.type(searchField(), "link");
    await waitFor(() => expect(pending.has("link")).toBe(true));
    expect(screen.getByRole("status").textContent).toMatch(/Searching/);
    expect(screen.queryByText(/Ask your memory/)).toBeNull();
    await user.type(searchField(), "er");
    await waitFor(() => expect(pending.has("linker")).toBe(true));
    await act(async () => pending.get("link")!([]));
    expect(screen.queryByText(/Nothing matches/)).toBeNull();
    expect(screen.getByRole("status").textContent).toMatch(/Searching/);
    await act(async () => pending.get("linker")!([]));
    expect(screen.getByText(/Nothing matches/)).toBeTruthy();
    expect(screen.queryByText(/Searching/)).toBeNull();
  });

  it("ignores a late unfiltered response after selecting a source", async () => {
    const user = userEvent.setup();
    let finish!: (hits: SearchHit[]) => void;
    invoke.mockImplementation((command: string, args?: { filters?: unknown }) => {
      if (command === "overview") return Promise.resolve(overview);
      if (command === "list_runs") return Promise.resolve(noRuns);
      if (command === "recall_history" || args?.filters) return Promise.resolve([]);
      if (command === "search") return new Promise<SearchHit[]>((resolve) => { finish = resolve; });
      return Promise.reject(new Error(command));
    });
    render(<App />);
    goTo("Search");
    await user.type(searchField(), "linker");
    await waitFor(() => expect(finish).toBeDefined());
    await user.selectOptions(screen.getByLabelText("Source"), "note");
    expect(await screen.findByText(/Nothing matches/)).toBeTruthy();
    await act(async () => finish([commandHit]));
    expect(screen.getByText(/Nothing matches/)).toBeTruthy();
  });

  it("filters preview records before limiting them", async () => {
    const args = { query: "npm", limit: 1 };
    const hits = await mockCall<SearchHit[]>("search", { ...args, filters: { agent: "codex", source: "command" } });
    expect(hits).toHaveLength(1);
    expect(hits[0].agent).toBe("codex");
    expect(await mockCall("search", { ...args, filters: { through: "1970-01-01" } })).toEqual([]);
  });

  it("shows guidance for an empty query without calling search", async () => {
    // No "search" entry: any unexpected Tauri command fails loud in respond().
    respond({ overview, recall_history: [], list_runs: noRuns });

    render(<App />);
    goTo("Search");

    expect(await screen.findByText(/Ask your memory about an error/)).toBeTruthy();
    expect(invoke).not.toHaveBeenCalledWith("search", expect.anything());
  });

  it("invokes search with the typed query and renders ranked hits", async () => {
    const user = userEvent.setup();
    respond({ overview, recall_history: [], list_runs: noRuns, search: [commandHit, noteHit] });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "linker");

    await waitFor(() => expect(invoke).toHaveBeenLastCalledWith("search", { query: "linker", limit: 20 }));

    const hits = await screen.findAllByText(/linker `cc` not found/);
    expect(hits.length).toBeGreaterThan(0);
    const first = hits[0].closest("li")!;
    expect(within(first).getByText("command")).toBeTruthy();
    expect(within(first).getByText("88")).toBeTruthy();
    expect(within(first).getByText(/matched 1 of 1 words/)).toBeTruthy();
    expect(within(first).getByRole("button", { name: /Open the command/ })).toBeTruthy();

    // The saved lesson renders as a "lesson" source, not a raw "note".
    const second = screen.getByText(/xcode-select --install/).closest("li")!;
    expect(within(second).getByText("lesson")).toBeTruthy();
  });

  it("expands the per-signal breakdown on selection and collapses it again", async () => {
    const user = userEvent.setup();
    respond({ overview, recall_history: [], list_runs: noRuns, search: [commandHit] });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "linker");
    const first = (await screen.findAllByText(/linker `cc` not found/))[0].closest("li")!;

    const why = within(first).getByRole("button", { name: /Why this result/ });
    expect(why.getAttribute("aria-expanded")).toBe("false");
    expect(within(first).queryByText("Ollama not running")).toBeNull();

    fireEvent.click(why);
    expect(why.getAttribute("aria-expanded")).toBe("true");
    expect(within(first).getByText("lexical")).toBeTruthy();
    expect(within(first).getByText("recency")).toBeTruthy();
    expect(within(first).getByText("Ollama not running")).toBeTruthy();

    fireEvent.click(why);
    expect(why.getAttribute("aria-expanded")).toBe("false");
    expect(within(first).queryByText("Ollama not running")).toBeNull();
  });

  it("drops stale hits and errors when the query changes and returns to the hint when cleared", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (command: string, args?: { query?: string }) => {
      if (command === "search" && args?.query === "linker") return [commandHit];
      if (command === "search" && args?.query === "linkerx") throw new Error("index unavailable");
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "linker");
    expect(await screen.findByText(/linker `cc` not found/)).toBeTruthy();

    // A new query typed over the old one; its request fails.
    await user.type(searchField(), "x");
    expect(await screen.findByText(/index unavailable/)).toBeTruthy();
    expect(screen.queryByText(/Searching/)).toBeNull();
    expect(screen.queryByText(/linker `cc` not found/)).toBeNull();

    await user.clear(searchField());
    expect(await screen.findByText(/Ask your memory about an error/)).toBeTruthy();
    expect(screen.queryByText(/index unavailable/)).toBeNull();
  });

  it("keeps the typed query in the nothing-matches empty state", async () => {
    const user = userEvent.setup();
    respond({ overview, recall_history: [], list_runs: noRuns, search: [] });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "zzz");

    const empty = await screen.findByText(/Nothing matches/);
    expect(empty.textContent).toContain("zzz");
  });

  it("clears the query via pointer and keyboard, resets expanded/error state, restores focus, and ignores delayed hits", async () => {
    const user = userEvent.setup();
    let resolveDelayed: ((hits: SearchHit[]) => void) | null = null;
    invoke.mockImplementation((command: string, args?: { query?: string }) => {
      if (command === "overview") return Promise.resolve(overview);
      if (command === "recall_history") return Promise.resolve([]);
      if (command === "list_runs") return Promise.resolve(noRuns);
      if (command === "search" && args?.query === "linker") return Promise.resolve([commandHit]);
      if (command === "search" && args?.query === "broken") return Promise.reject(new Error("index unavailable"));
      if (command === "search" && args?.query === "slow") {
        return new Promise<SearchHit[]>((resolve) => {
          resolveDelayed = resolve;
        });
      }
      return Promise.reject(new Error(`unexpected Tauri command: ${command}`));
    });

    render(<App />);
    goTo("Search");

    // Hidden when empty.
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();

    // Pointer clear resets query and expanded result, returns focus to input.
    await user.type(searchField(), "linker");
    const first = (await screen.findAllByText(/linker `cc` not found/))[0].closest("li")!;
    fireEvent.click(within(first).getByRole("button", { name: /Why this result/ }));
    expect(within(first).getByText("lexical")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect((searchField() as HTMLInputElement).value).toBe("");
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
    expect(document.activeElement).toBe(searchField());
    expect(await screen.findByText(/Ask your memory about an error/)).toBeTruthy();

    // Keyboard clear resets error state and returns focus to input.
    await user.type(searchField(), "broken");
    expect(await screen.findByText(/index unavailable/)).toBeTruthy();
    const clearBtn = screen.getByRole("button", { name: "Clear search" });
    clearBtn.focus();
    await user.keyboard("{Enter}");
    expect((searchField() as HTMLInputElement).value).toBe("");
    expect(screen.queryByText(/index unavailable/)).toBeNull();
    expect(document.activeElement).toBe(searchField());

    // Delayed response arriving after clear is ignored.
    await user.type(searchField(), "slow");
    await waitFor(() => expect(resolveDelayed).not.toBeNull());
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(screen.queryByText(/Searching/)).toBeNull();
    await act(async () => {
      resolveDelayed!([commandHit]);
    });
    expect(screen.queryByText(/linker `cc` not found/)).toBeNull();
    expect(screen.getByText(/Ask your memory about an error/)).toBeTruthy();
  });
});

describe("Run details drawer", () => {
  it("loads the command's output and what ran next, then restores keyboard focus on Escape", async () => {
    const user = userEvent.setup();
    respond({ overview, recall_history: [], list_runs: noRuns, search: [commandHit], run_detail: runDetail });

    render(<App />);
    goTo("Search");
    await user.type(searchField(), "linker");
    const opener = await screen.findByRole("button", { name: /Open the command/ });
    opener.focus();
    await user.keyboard("{Enter}");

    const dialog = await screen.findByRole("dialog", { name: "Command run" });
    expect(document.activeElement).toBe(within(dialog).getByRole("button", { name: "Close" }));
    expect(invoke).toHaveBeenCalledWith("run_detail", { id: 412 });
    expect(within(dialog).getByText("Command #412")).toBeTruthy();
    expect(within(dialog).getByText("cargo build --release")).toBeTruthy();
    expect(within(dialog).getByText("exit 101")).toBeTruthy();
    expect(within(dialog).getByText("Error output")).toBeTruthy();
    expect(within(dialog).getByText(/error: linker `cc` not found/)).toBeTruthy();
    expect(within(dialog).getByText(/Compiling arm-control/)).toBeTruthy();

    expect(within(dialog).getByText("What ran next here")).toBeTruthy();
    expect(within(dialog).getByText("git status --short")).toBeTruthy();

    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.activeElement).toBe(opener);
  });

  it("restores the original opener via Close after opening a related run in StrictMode", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (command: string, args?: { id?: number }) => {
      if (command === "overview") return overview;
      if (command === "recall_history" || command === "list_runs") return [];
      if (command === "search") return [commandHit];
      if (command === "run_detail" && args?.id === failedRun.id) return runDetail;
      if (command === "run_detail" && args?.id === nextRun.id) {
        return { run: nextRun, stdout: "Done", stderr: "", next: [] };
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<StrictMode><App /></StrictMode>);
    goTo("Search");
    await user.type(searchField(), "linker");
    const opener = await screen.findByRole("button", { name: /Open the command/ });
    opener.focus();
    await user.keyboard("{Enter}");

    const dialog = screen.getByRole("dialog", { name: "Command run" });
    expect(document.activeElement).toBe(within(dialog).getByRole("button", { name: "Close" }));
    const related = await within(dialog).findByRole("button", { name: /git status --short/ });
    related.focus();
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("Command #413")).toBeTruthy();
    expect(await within(dialog).findByText("Done")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("run_detail", { id: 413 });

    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.activeElement).toBe(opener);
  });

  it("does not steal focus on rerender and listens to the latest close callback", async () => {
    const user = userEvent.setup();
    respond({ run_detail: runDetail });
    render(<button type="button">Open run</button>);
    const opener = screen.getByRole("button", { name: "Open run" });
    opener.focus();
    const onOpen = vi.fn();
    const onClose = vi.fn();
    const nextClose = vi.fn();
    const { rerender, unmount } = render(<RunDrawer id={412} onOpen={onOpen} onClose={onClose} />);
    const dialog = screen.getByRole("dialog", { name: "Command run" });
    const related = await within(dialog).findByRole("button", { name: /git status --short/ });
    related.focus();
    rerender(<RunDrawer id={412} onOpen={onOpen} onClose={nextClose} />);
    expect(document.activeElement).toBe(related);
    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
    expect(nextClose).toHaveBeenCalledTimes(1);
    unmount();
    expect(document.activeElement).toBe(opener);
  });

  it("does not try to restore a removed opener", async () => {
    respond({ run_detail: runDetail });
    const { unmount: removeOpener } = render(<button type="button">Open run</button>);
    const opener = screen.getByRole("button", { name: "Open run" });
    opener.focus();
    const { unmount } = render(<RunDrawer id={412} onOpen={vi.fn()} onClose={vi.fn()} />);
    const dialog = screen.getByRole("dialog", { name: "Command run" });
    expect(document.activeElement).toBe(within(dialog).getByRole("button", { name: "Close" }));
    await within(dialog).findByText("cargo build --release");
    removeOpener();
    const restore = vi.spyOn(opener, "focus");
    expect(opener.isConnected).toBe(false);
    unmount();
    expect(restore).not.toHaveBeenCalled();
    restore.mockRestore();
  });
});

describe("Recall page", () => {
  it("renders the event history with the exact agent-facing wording", async () => {
    respond({ overview, recall_history: [warning, note], list_runs: noRuns });

    render(<App />);
    goTo("Recall");

    const summary = await screen.findByText(/notes shown,/);
    expect(summary.textContent).toContain("7");

    expect(invoke).toHaveBeenCalledWith("recall_history", { limit: 200 });
    expect(screen.getByText(/Warning before/)).toBeTruthy();
    expect(screen.getByText(/Note after/)).toBeTruthy();
    expect(screen.getByText(/failed in this directory/)).toBeTruthy();
    expect(screen.getByText("then passed")).toBeTruthy();
    expect(screen.getByText("followed, worked")).toBeTruthy();
    expect(screen.getByText("~/code/site")).toBeTruthy();
  });

  it("clears the load error after a later refresh succeeds", async () => {
    invoke.mockRejectedValueOnce("history unavailable").mockResolvedValueOnce([warning]);
    const props = { overview, refresh: () => {}, go: () => {}, openRun: () => {} };

    const { rerender } = render(<RecallPage {...props} refreshKey={0} />);
    expect(await screen.findByText("history unavailable")).toBeTruthy();

    rerender(<RecallPage {...props} refreshKey={1} />);
    expect(await screen.findByText(/Warning before/)).toBeTruthy();
    expect(screen.queryByText("history unavailable")).toBeNull();
  });

  it("ignores a late failure from an older refresh", async () => {
    let rejectOlder: (reason: unknown) => void = () => {};
    invoke
      .mockImplementationOnce(() => new Promise((_, reject) => { rejectOlder = reject; }))
      .mockResolvedValueOnce([warning]);
    const props = { overview, refresh: () => {}, go: () => {}, openRun: () => {} };

    const { rerender } = render(<RecallPage {...props} refreshKey={0} />);
    rerender(<RecallPage {...props} refreshKey={1} />);
    expect(await screen.findByText(/Warning before/)).toBeTruthy();

    await act(async () => {
      rejectOlder("history unavailable");
    });
    expect(screen.queryByText("history unavailable")).toBeNull();
    expect(screen.getByText(/Warning before/)).toBeTruthy();
  });
});
