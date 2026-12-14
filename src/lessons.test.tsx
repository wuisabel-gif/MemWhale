import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { goTo, noRuns, overview, respond } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { Lesson } from "./types";

beforeEach(() => {
  invoke.mockReset();
});

afterEach(cleanup);

const sampleLessons: Lesson[] = [
  {
    id: 1,
    label: "Run cargo clean after switching target triples.",
    provenance: "human · 2026-11-01",
    approved: true,
    created_at: "2026-11-01T10:00:00Z",
  },
  {
    id: 2,
    label: "Install pkg-config before building openssl-sys.",
    provenance: "claude-code · 2026-11-02",
    approved: false,
    created_at: "2026-11-02T12:00:00Z",
  },
];

describe("Lessons page", () => {
  it("stays silent about empty state while list_lessons is still pending (loading)", async () => {
    let resolveLessons!: (lessons: Lesson[]) => void;
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      if (command === "list_lessons") {
        return new Promise<Lesson[]>((resolve) => (resolveLessons = resolve));
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Lessons");

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("list_lessons", undefined));
    expect(screen.queryByText("No lessons yet. The first one is the most useful.")).toBeNull();

    resolveLessons([]);
    expect(await screen.findByText("No lessons yet. The first one is the most useful.")).toBeTruthy();
  });

  it("shows the empty state when list_lessons returns an empty array", async () => {
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: [] });

    render(<App />);
    goTo("Lessons");

    expect(await screen.findByText("No lessons yet. The first one is the most useful.")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("list_lessons", undefined);
  });

  it("renders returned lessons with label, provenance, and Approve button for unapproved items", async () => {
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: sampleLessons });

    render(<App />);
    goTo("Lessons");

    expect(await screen.findByText("Run cargo clean after switching target triples.")).toBeTruthy();
    expect(screen.getByText("human · 2026-11-01")).toBeTruthy();
    expect(screen.getByText("Install pkg-config before building openssl-sys.")).toBeTruthy();
    expect(screen.getByText("claude-code · 2026-11-02")).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /Approve/ })).toHaveLength(1);
    expect(invoke).toHaveBeenCalledWith("list_lessons", undefined);
  });

  it("shows both Ctrl+Enter and Command+Enter save shortcuts in the composer hint", async () => {
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: [] });

    render(<App />);
    goTo("Lessons");

    expect(await screen.findByText(/Ctrl\+Enter or Command\+Enter saves/)).toBeTruthy();
  });

  it.each(["ctrlKey", "metaKey"])("saves once with %s+Enter and leaves plain Enter alone", async (modifier) => {
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => { finish = resolve; });
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: [], add_lesson: pending });
    render(<App />);
    goTo("Lessons");
    const field = await screen.findByPlaceholderText(/On this Mac/);
    fireEvent.change(field, { target: { value: "First lesson" } });
    const saves = () => invoke.mock.calls.filter(([name]) => name === "add_lesson");
    expect(fireEvent.keyDown(field, { key: "Enter" })).toBe(true);
    expect(saves()).toHaveLength(0);
    const shortcut = { key: "Enter", [modifier]: true };
    expect(fireEvent.keyDown(field, shortcut)).toBe(false);
    fireEvent.keyDown(field, { ...shortcut, repeat: true });
    fireEvent.keyDown(field, shortcut);
    expect(saves()).toEqual([["add_lesson", { text: "First lesson" }]]);
    finish();
    await waitFor(() => expect((field as HTMLTextAreaElement).value).toBe(""));
  });

  it("shows an error banner when list_lessons rejects", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      if (command === "list_lessons") throw new Error("lessons query failed");
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Lessons");

    expect(await screen.findByText(/lessons query failed/)).toBeTruthy();
    expect(screen.queryByText("No lessons yet. The first one is the most useful.")).toBeNull();
    expect(invoke).toHaveBeenCalledWith("list_lessons", undefined);
  });
});
