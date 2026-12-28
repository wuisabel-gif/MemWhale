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
    status: "active",
    revision: "r1",
    observations: { helpful: 2, doubted: 0, worked: 3, failed: 0, quoted: 4, delivered: 7 },
    label: "Run cargo clean after switching target triples.",
    provenance: "human · 2026-11-01",
    evidence: "trusted: helpful 2, worked 3",
    approved: true,
    created_at: "2026-11-01T10:00:00Z",
  },
  {
    id: 2,
    status: "active",
    proposed_by: "claude-code",
    revision: "r2",
    label: "Install pkg-config before building openssl-sys.",
    provenance: "claude-code · 2026-11-02",
    evidence: "no evidence",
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
    expect(screen.getByText("human · 2026-11-01 · trusted: helpful 2, worked 3")).toBeTruthy();
    expect(screen.getByText("Install pkg-config before building openssl-sys.")).toBeTruthy();
    expect(screen.getByText("claude-code · 2026-11-02 · no evidence")).toBeTruthy();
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

  it("ignores a stale list_lessons rejection that arrives after a newer load succeeds", async () => {
    const requests: Array<{ resolve: (lessons: Lesson[]) => void; reject: (e: Error) => void }> = [];
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      if (command === "list_lessons") {
        return new Promise<Lesson[]>((resolve, reject) => requests.push({ resolve, reject }));
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Lessons");
    await waitFor(() => expect(requests).toHaveLength(1));
    fireEvent.focus(window);
    await waitFor(() => expect(requests).toHaveLength(2));

    requests[1].resolve(sampleLessons);
    expect(await screen.findByText("Run cargo clean after switching target triples.")).toBeTruthy();

    requests[0].reject(new Error("stale lessons failure"));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryByText(/stale lessons failure/)).toBeNull();
    expect(screen.getByText("Run cargo clean after switching target triples.")).toBeTruthy();
  });

  it("keeps a failed save error visible when an unrelated list_lessons load succeeds", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      if (command === "list_lessons") return sampleLessons;
      if (command === "add_lesson") throw new Error("save failed");
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Lessons");
    const field = await screen.findByPlaceholderText(/On this Mac/);
    fireEvent.change(field, { target: { value: "A lesson that fails to save" } });
    fireEvent.click(screen.getByRole("button", { name: "Save lesson" }));
    expect(await screen.findByText(/save failed/)).toBeTruthy();

    fireEvent.focus(window);
    await waitFor(() =>
      expect(invoke.mock.calls.filter(([name]) => name === "list_lessons")).toHaveLength(2),
    );
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getByText(/save failed/)).toBeTruthy();
  });

  it("clears a list_lessons error after a successful refresh and ignores stale responses", async () => {
    let failLoad = true;
    invoke.mockImplementation(async (command: string) => {
      if (command === "overview") return overview;
      if (command === "recall_history") return [];
      if (command === "list_runs") return noRuns;
      if (command === "list_lessons") {
        if (failLoad) {
          failLoad = false;
          throw new Error("lessons query failed");
        }
        return sampleLessons;
      }
      throw new Error(`unexpected Tauri command: ${command}`);
    });

    render(<App />);
    goTo("Lessons");

    expect(await screen.findByText(/lessons query failed/)).toBeTruthy();
    fireEvent.focus(window);
    expect(await screen.findByText("Run cargo clean after switching target triples.")).toBeTruthy();
    expect(screen.queryByText(/lessons query failed/)).toBeNull();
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

describe("Memory inbox", () => {
  it("asks for pending lessons before the limit and confirms rejection", async () => {
    invoke.mockImplementation(async (name: string, args?: {pendingOnly?: boolean}) => {
      if (name === "overview") return overview;
      if (name === "list_lessons") return args?.pendingOnly ? [sampleLessons[1]] : sampleLessons;
      if (name === "delete_lesson") return undefined;
      return [];
    });
    render(<App />);
    goTo("Lessons");
    expect(await screen.findByText("Proposed by claude-code")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Pending (1)" }));
    const reject = await screen.findByRole("button", { name: "Reject" });
    expect(invoke).toHaveBeenCalledWith("list_lessons", { pendingOnly: true });
    expect(screen.queryByText(sampleLessons[0].label)).toBeNull();
    expect(screen.queryByRole("button", {name: "Correct"})).toBeNull();
    fireEvent.click(reject);
    expect(invoke.mock.calls.some(([name]) => name === "delete_lesson")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));
    expect(invoke).toHaveBeenCalledWith("delete_lesson", { id: 2, revision: "r2" });
  });

  it("shows evidence and sends the reviewed revision only on explicit correction", async () => {
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: sampleLessons, correct_lesson: null });
    render(<App />);
    goTo("Lessons");
    fireEvent.click(await screen.findByText("Evidence details"));
    expect(screen.getByText(/Delivered 7 times/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Correct" }));
    const input = screen.getByLabelText("Corrected lesson");
    const save = screen.getByRole("button", { name: "Save correction" }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    fireEvent.change(input, {target:{value:"  Use a separate target directory.  "}});
    fireEvent.click(save);
    expect(invoke).toHaveBeenCalledWith("correct_lesson", {
      id: 1, revision: "r1", text: "Use a separate target directory."
    });
    await waitFor(() => expect(screen.queryByLabelText("Corrected lesson")).toBeNull());
  });

  it("never prefills a masked value and distinguishes retirement from deletion", async () => {
    const row = { ...sampleLessons[0], label: "password=[REDACTED]" };
    respond({ overview, recall_history: [], list_runs: noRuns, list_lessons: [row], retire_lesson: null });
    render(<App />);
    goTo("Lessons");
    fireEvent.click(await screen.findByRole("button", { name: "Correct" }));
    expect((screen.getByLabelText("Corrected lesson") as HTMLTextAreaElement).value).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    fireEvent.click(screen.getByRole("button", { name: "Retire" }));
    expect(invoke.mock.calls.some(([name]) => name === "retire_lesson")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Confirm retirement" }));
    expect(invoke).toHaveBeenCalledWith("retire_lesson", { id: 1, revision: "r1" });
    expect(invoke.mock.calls.some(([name]) => name === "delete_lesson")).toBe(false);
    await waitFor(() => expect(screen.queryByText("Confirm retirement")).toBeNull());
  });
});
