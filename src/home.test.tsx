import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { overview, respond } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { RecallEvent, Run } from "./types";

// Home is the page App opens on, so these tests never navigate: what the page
// asks for and what it shows when the answer is empty, full, or missing is the
// whole subject.
const FAILURES_EMPTY = "No failures on record. Calm seas.";
const NOTES_EMPTY = "No notes or warnings yet. They appear when a failure with a known fix comes back.";

const failure: Run = {
  id: 412,
  command: "cargo build --release",
  cwd: "/home/ada/code/robot-arm",
  agent: "claude",
  exit_code: 101,
  created_at: "2026-11-30T10:00:00Z",
  notes: "",
};

const note: RecallEvent = {
  id: 31,
  kind: "warning",
  at: "2026-11-30T10:05:00Z",
  agent: "codex",
  cwd: "/home/ada/code/site",
  command: "npm test",
  stem: "npm test",
  text: "MemoryWhale: `npm test` failed in this directory and has not passed since. Lesson: run npm ci after switching branches.",
  outcome: "then passed",
};

/** The card that holds the notes list, not the hero device that mirrors the first note. */
function notesCard() {
  return screen.getByText("Latest from your agents").closest("section")!;
}

beforeEach(() => {
  invoke.mockReset();
});

afterEach(cleanup);

describe("Home page", () => {
  it("shows the failures and notes empty states when both lists come back empty", async () => {
    respond({ overview, recall_history: [], list_runs: [] });

    render(<App />);

    expect(await screen.findByText(FAILURES_EMPTY)).toBeTruthy();
    expect(screen.getByText(NOTES_EMPTY)).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("list_runs", { failuresOnly: true, limit: 5 });
    expect(invoke).toHaveBeenCalledWith("recall_history", { limit: 4 });
  });

  it("renders a failure with its command, exit code, directory and agent", async () => {
    respond({ overview, recall_history: [], list_runs: [failure] });

    render(<App />);

    expect(await screen.findByText("cargo build --release")).toBeTruthy();
    expect(screen.getByText("exit 101")).toBeTruthy();
    expect(screen.getByText(/~\/code\/robot-arm/)).toBeTruthy();
    expect(within(screen.getByText("Recent failures").closest("section")!).getByText("claude")).toBeTruthy();
    expect(screen.queryByText(FAILURES_EMPTY)).toBeNull();
  });

  it("renders a note with its kind, command, agent and outcome", async () => {
    respond({ overview, recall_history: [note], list_runs: [] });

    render(<App />);

    const row = (await screen.findByText("npm test", { selector: "code" })).closest("li")!;
    expect(within(row).getByText(/warning ·/)).toBeTruthy();
    expect(within(row).getByText("codex")).toBeTruthy();
    expect(within(row).getByText("then passed")).toBeTruthy();
    expect(within(notesCard()).queryByText(NOTES_EMPTY)).toBeNull();
    expect(screen.getByText(FAILURES_EMPTY)).toBeTruthy();
  });

  it("falls back to the empty states when loading fails, with no error shown", async () => {
    // Today both requests swallow their rejection (`.then(setX, () => setX([]))`),
    // so a broken store looks exactly like an empty one. This pins that
    // behavior: if the page ever starts reporting the failure, this test is the
    // one that has to change.
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history" || command === "list_runs") {
        throw new Error(`${command} failed`);
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);

    expect(await screen.findByText(FAILURES_EMPTY)).toBeTruthy();
    expect(screen.getByText(NOTES_EMPTY)).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText(/recall_history failed|list_runs failed/)).toBeNull();
  });
});
