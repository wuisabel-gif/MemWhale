import { act, cleanup, render, screen, waitFor, fireEvent, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { goTo, noRuns, overview, respond } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { Run } from "./types";

beforeEach(() => {
  invoke.mockReset();
});

afterEach(cleanup);

const sampleRuns: Run[] = [
  {
    id: 1,
    command: "cargo test",
    cwd: "/repo",
    agent: "claude",
    exit_code: 0,
    created_at: "2026-12-01T10:00:00Z",
    notes: "",
  },
  {
    id: 2,
    command: "cargo build --release",
    cwd: "/repo",
    agent: "codex",
    exit_code: 101,
    created_at: "2026-12-01T11:00:00Z",
    notes: "linker failed",
  },
];

describe("Commands page", () => {
  it("stays silent while list_runs is pending, then shows the empty state", async () => {
    // Several components call list_runs (Home and Commands); resolve them all,
    // since each effect run creates its own pending promise.
    const resolvers: Array<(runs: Run[]) => void> = [];
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_lessons") return [];
      if (command === "list_runs") {
        return new Promise<Run[]>((resolve) => resolvers.push(resolve));
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Commands");

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("list_runs", expect.objectContaining({ failuresOnly: false, limit: 300 })));
    expect(screen.queryByText(/No commands/)).toBeNull();

    resolvers.forEach((resolve) => resolve([]));
    // list_runs is debounced 150ms per effect run; give the update a moment.
    await waitFor(() => expect(screen.getByText(/No commands yet/)).toBeTruthy(), { timeout: 2000 });
  });

  it("shows the no-match message when the filtered request returns nothing", async () => {
    // The backend does the filtering; the page just renders what list_runs
    // returns for the query it sent.
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_lessons") return [];
      if (command === "list_runs") return sampleRuns;
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Commands");
    await screen.findByText("cargo test");

    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_lessons") return [];
      if (command === "list_runs") return [];
      throw new Error(`unexpected Tauri command: ${command}`);
    });
    fireEvent.change(screen.getByPlaceholderText("Filter by command, error, folder…"), {
      target: { value: "nothing-matches-this" },
    });
    expect(await screen.findByText("No commands match.")).toBeTruthy();
  });

  it("renders each run's command in a day group", async () => {
    respond({ overview, recall_history: [], list_lessons: [], list_runs: sampleRuns });

    render(<App />);
    goTo("Commands");

    expect(await screen.findByText("cargo test")).toBeTruthy();
    expect(screen.getByText("cargo build --release")).toBeTruthy();
    // The day label comes from Intl with the runtime locale, so match loosely.
    expect(screen.getByText(/December 1/)).toBeTruthy();
  });

  it("keeps runs from the same weekday and date in different years in separate groups", async () => {
    // Both are Mondays, January 1, at local noon.
    const at = (year: number) => new Date(year, 0, 1, 12).toISOString();
    const yearRuns: Run[] = [
      { id: 10, command: "npm run build", cwd: "/repo", agent: "claude", exit_code: 0, created_at: at(2024), notes: "" },
      { id: 11, command: "npm test", cwd: "/repo", agent: "claude", exit_code: 0, created_at: at(2024), notes: "" },
      { id: 12, command: "make old", cwd: "/repo", agent: "codex", exit_code: 0, created_at: at(2018), notes: "" },
    ];
    respond({ overview, recall_history: [], list_lessons: [], list_runs: yearRuns });

    const { container } = render(<App />);
    goTo("Commands");
    await screen.findByText("make old");

    const labels = Array.from(container.querySelectorAll(".day-label")).map((el) => el.textContent ?? "");
    expect(labels).toHaveLength(2);
    expect(labels[0]).toMatch(/2024/);
    expect(labels[1]).toMatch(/2018/);
    const groupSizes = Array.from(container.querySelectorAll(".run-list")).map((el) => el.children.length);
    expect(groupSizes).toEqual([2, 1]);
  });

  it("groups unreadable timestamps under one Undated heading", async () => {
    const runs = [
      { ...sampleRuns[0], command: "make first", created_at: "unknown" },
      { ...sampleRuns[1], command: "make dated" },
      { ...sampleRuns[0], id: 3, command: "make last", created_at: "not-a-date" },
    ];
    respond({ overview, recall_history: [], list_lessons: [], list_runs: runs });
    render(<App />);
    goTo("Commands");

    const heading = await screen.findByRole("heading", { name: /^Undated/ });
    expect(heading.textContent).toMatch(/^Undated\s+2$/);
    const undated = within(heading.closest("section")!);
    expect(undated.getByText("make first")).toBeTruthy();
    expect(undated.getByText("make last")).toBeTruthy();
    const dated = within(screen.getByText("make dated").closest("section")!);
    expect(dated.getByRole("heading").textContent).toMatch(/\s1$/);
  });

  it("re-requests with the filter text and the failures-only switch", async () => {
    respond({ overview, recall_history: [], list_lessons: [], list_runs: sampleRuns });

    render(<App />);
    goTo("Commands");
    await screen.findByText("cargo test");
    invoke.mockClear();

    fireEvent.change(screen.getByPlaceholderText("Filter by command, error, folder…"), {
      target: { value: "cargo build" },
    });
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "list_runs",
        expect.objectContaining({ query: "cargo build", failuresOnly: false }),
      ),
    );

    fireEvent.click(screen.getByRole("button", { name: "Failures" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith(
        "list_runs",
        expect.objectContaining({ query: "cargo build", failuresOnly: true }),
      ),
    );
  });

  it("clears rows from the previous filter while the new request is pending", async () => {
    respond({ overview, recall_history: [], list_lessons: [], list_runs: sampleRuns });

    render(<App />);
    goTo("Commands");
    await screen.findByText("cargo test");

    fireEvent.focus(window);
    expect(screen.getByText("cargo test")).toBeTruthy();

    // Keep the first Failures request pending while the query changes.
    let resolveFailures: (runs: Run[]) => void = () => {};
    invoke.mockImplementation(async (command: string, args?: { failuresOnly?: boolean; limit?: number; query?: string }) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_lessons") return [];
      if (command === "list_runs" && args?.failuresOnly && args?.limit === 300) {
        if (args.query === "build") return [sampleRuns[1]];
        return new Promise<Run[]>((resolve) => (resolveFailures = resolve));
      }
      if (command === "list_runs") return sampleRuns;
      throw new Error(`unexpected Tauri command: ${command}`);
    });
    fireEvent.click(screen.getByRole("button", { name: "Failures" }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("list_runs", expect.objectContaining({ failuresOnly: true, limit: 300 })),
    );
    await waitFor(() => expect(screen.queryByText("cargo test")).toBeNull());
    expect(screen.queryByText("cargo build --release")).toBeNull();
    expect(screen.queryByText(/No commands/)).toBeNull();

    fireEvent.change(screen.getByPlaceholderText("Filter by command, error, folder…"), {
      target: { value: "build" },
    });
    await screen.findByText("cargo build --release");
    await act(async () => resolveFailures([]));
    expect(screen.getByText("cargo build --release")).toBeTruthy();
  });

  it("shows an error banner when list_runs rejects", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_lessons") return [];
      if (command === "list_runs") throw new Error("list_runs query failed");
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Commands");

    expect(await screen.findByText(/list_runs query failed/)).toBeTruthy();
    expect(screen.queryByText(/No commands/)).toBeNull();
    expect(invoke).toHaveBeenCalledWith("list_runs", expect.anything());
  });
});
