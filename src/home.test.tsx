import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { noRuns, overview, respond } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { RecallEvent, Run } from "./types";

beforeEach(() => {
  invoke.mockReset();
});

afterEach(cleanup);

const sampleFailures: Run[] = [
  {
    id: 42,
    command: "cargo test --workspace",
    cwd: "/home/ada/src/app",
    agent: "claude",
    exit_code: 101,
    created_at: "2026-12-07T10:00:00Z",
    notes: "",
  },
];

const sampleEvents: RecallEvent[] = [
  {
    id: 7,
    kind: "warning",
    at: "2026-12-07T10:05:00Z",
    agent: "codex",
    cwd: "/home/ada/src/app",
    command: "npm run build -- --strict",
    stem: "npm run build",
    text: "Run npm ci first after switching branches.",
    outcome: "then passed",
  },
  {
    id: 8,
    kind: "note",
    at: "2026-12-07T09:50:00Z",
    agent: "claude",
    cwd: "/home/ada/src/app",
    command: "pytest tests/unit",
    stem: "pytest",
    text: "Set PYTHONPATH=src before invoking pytest directly.",
    outcome: "worked",
  },
];

describe("Home page", () => {
  it("shows both empty states when there are no failures or recall events", async () => {
    respond({ overview, recall_history: [], list_runs: noRuns });

    render(<App />);

    expect(await screen.findByText("No failures on record. Calm seas.")).toBeTruthy();
    expect(
      screen.getByText("No notes or warnings yet. They appear when a failure with a known fix comes back."),
    ).toBeTruthy();
    expect(screen.getByText("Latest note")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("recall_history", { limit: 4 });
    expect(invoke).toHaveBeenCalledWith("list_runs", { failuresOnly: true, limit: 5 });
  });

  it("renders a recent failure row with exit badge, command, agent, and opens run detail on click", async () => {
    respond({
      overview,
      recall_history: [],
      list_runs: sampleFailures,
      run_detail: { run: sampleFailures[0], stdout: "", stderr: "error[E0308]", next: [] },
    });

    render(<App />);

    const failuresCard = screen.getByRole("heading", { name: "Recent failures" }).closest("section")!;
    expect(await within(failuresCard).findByText("cargo test --workspace")).toBeTruthy();
    expect(within(failuresCard).getByText("exit 101")).toBeTruthy();
    expect(within(failuresCard).getByText("claude")).toBeTruthy();
    expect(within(failuresCard).queryByText("No failures on record. Calm seas.")).toBeNull();

    fireEvent.click(within(failuresCard).getByRole("button", { name: /cargo test --workspace/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("run_detail", { id: 42 }));
  });

  it("renders notes and warnings in Latest from your agents and shows events[0] in LatestNote", async () => {
    respond({ overview, recall_history: sampleEvents, list_runs: noRuns });

    render(<App />);

    const latestCard = screen.getByRole("heading", { name: "Latest from your agents" }).closest("section")!;
    expect(await within(latestCard).findByText("npm run build")).toBeTruthy();
    expect(within(latestCard).getByText(/warning ·/)).toBeTruthy();
    expect(within(latestCard).getByText("codex")).toBeTruthy();
    expect(within(latestCard).getByText("then passed")).toBeTruthy();

    expect(within(latestCard).getByText("pytest")).toBeTruthy();
    expect(within(latestCard).getByText(/note ·/)).toBeTruthy();
    expect(within(latestCard).getByText("claude")).toBeTruthy();
    expect(within(latestCard).getByText("worked")).toBeTruthy();

    // Hero LatestNote device renders events[0]
    expect(screen.getByText(/Warning to codex,/)).toBeTruthy();
    expect(screen.getByText("Run npm ci first after switching branches.")).toBeTruthy();
  });

  it("falls back silently to the empty states when recall_history and list_runs reject", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") throw new Error("recall store unavailable");
      if (command === "list_runs") throw new Error("runs store unavailable");
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);

    expect(await screen.findByText("No failures on record. Calm seas.")).toBeTruthy();
    expect(
      screen.getByText("No notes or warnings yet. They appear when a failure with a known fix comes back."),
    ).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText(/unavailable/)).toBeNull();
  });
});
