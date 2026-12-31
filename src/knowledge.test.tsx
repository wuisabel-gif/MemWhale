import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { goTo, overview } from "./test/helpers";
import { invoke } from "./test/tauri";
import type { Knowledge } from "./types";

const statement = (id: number, text: string, status: string): Knowledge => ({
  id,
  text,
  kind: "preference",
  project: null,
  sensitivity: status === "approved" ? "internal" : "sensitive",
  status,
  platform: "claude_code"
});

let store: Knowledge[];

beforeEach(() => {
  store = [statement(2, "I prefer small pull requests", "proposed"), statement(1, "Never use em dashes", "approved")];
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case "overview":
        return overview;
      case "recall_history":
      case "list_runs":
        return [];
      case "knowledge_pack":
        return "private context";
      case "knowledge_list":
        return store.filter((s) => s.status === args.status);
      case "knowledge_import":
        store = [statement(3, "From now on run the tests first", "proposed"), ...store];
        return { files: 4, messages: 20, proposed: 1, already_known: 2, export_found: false };
      case "knowledge_decide":
        store = store.map((s) => (s.id === args.id ? { ...s, status: args.decision === "reject" ? "rejected" : "approved" } : s));
        return null;
      default:
        throw new Error(`unexpected Tauri command: ${command}`);
    }
  });
});
afterEach(cleanup);

function startOverlappingLoads() {
  const list = invoke.getMockImplementation()!;
  const requests: Array<{ resolve: (rows: Knowledge[]) => void; reject: (error: Error) => void }> = [];
  invoke.mockImplementation((command: string, args: Record<string, unknown> = {}) => {
    if (command === "knowledge_list" && args.status === "proposed") {
      return new Promise<Knowledge[]>((resolve, reject) => requests.push({ resolve, reject }));
    }
    return list(command, args);
  });

  render(<App />);
  goTo("Knowledge");
  fireEvent.focus(window);
  return requests;
}

describe("Knowledge page", () => {
  it("clears stale copy feedback and allows retry after clipboard failure", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", Object.create(navigator, { clipboard: { value: { writeText } } }));
    try {
      render(<App />);
      goTo("Knowledge");
      const copy = await screen.findByRole("button", { name: "Copy as context for an assistant" });
      fireEvent.click(copy);
      await screen.findByRole("button", { name: "Copied" });

      let deny!: (reason: Error) => void;
      writeText.mockImplementationOnce(() => new Promise<void>((_, reject) => { deny = reject; }));
      fireEvent.click(copy);
      await waitFor(() => expect(writeText).toHaveBeenCalledTimes(2));
      expect(copy.hasAttribute("disabled")).toBe(true);
      fireEvent.click(copy);
      deny(new Error("private context"));
      await screen.findByText(/Could not copy to the clipboard/);
      expect(writeText).toHaveBeenCalledTimes(2);
      expect(screen.queryByText(/private context/)).toBeNull();
      expect(screen.queryByRole("button", { name: "Copied" })).toBeNull();

      fireEvent.click(screen.getByRole("button", { name: "Copy as context for an assistant" }));
      await screen.findByRole("button", { name: "Copied" });
      expect(screen.queryByText(/Could not copy to the clipboard/)).toBeNull();
      expect(writeText).toHaveBeenLastCalledWith("private context");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("imports with one button and moves a statement on approval", async () => {
    render(<App />);
    goTo("Knowledge");
    await screen.findByText("I prefer small pull requests");

    fireEvent.click(screen.getByRole("button", { name: /Import my conversations/ }));
    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("1 new statements are waiting below");
    expect(status.textContent).toContain("No ChatGPT or Claude export was found");
    expect(invoke).toHaveBeenCalledWith("knowledge_import", undefined);

    const row = (await screen.findByText("From now on run the tests first")).closest("li")!;
    fireEvent.click(within(row).getByRole("button", { name: /Approve/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("knowledge_decide", { id: 3, decision: "approve" }));
    await screen.findByText("Approved (2)");
    expect(screen.getByText("Waiting for you (1)")).toBeTruthy();
  });

  it("clears the load error once both lists load on a refresh", async () => {
    const list = invoke.getMockImplementation()!;
    let failProposed = true;
    invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "knowledge_list" && args.status === "proposed" && failProposed) {
        failProposed = false;
        throw new Error("proposed list failed");
      }
      return list(command, args);
    });

    render(<App />);
    goTo("Knowledge");
    expect(await screen.findByText(/proposed list failed/)).toBeTruthy();

    fireEvent.focus(window);
    expect(await screen.findByText("I prefer small pull requests")).toBeTruthy();
    expect(screen.getByText("Never use em dashes")).toBeTruthy();
    expect(screen.queryByText(/proposed list failed/)).toBeNull();
  });

  it("ignores a late success after a newer refresh failed", async () => {
    const [older, newer] = startOverlappingLoads();
    await act(async () => newer.reject(new Error("refresh failed")));
    expect(screen.getByText(/refresh failed/)).toBeTruthy();

    await act(async () => older.resolve([statement(3, "Old proposal", "proposed")]));
    expect(screen.queryByText("Old proposal")).toBeNull();
    expect(screen.getByText(/refresh failed/)).toBeTruthy();
  });

  it("ignores a late failure after a newer refresh succeeded", async () => {
    const [older, newer] = startOverlappingLoads();
    await act(async () => newer.resolve([statement(3, "New proposal", "proposed")]));
    expect(screen.getByText("New proposal")).toBeTruthy();

    await act(async () => older.reject(new Error("old load failed")));
    expect(screen.queryByText(/old load failed/)).toBeNull();
    expect(screen.getByText("New proposal")).toBeTruthy();
  });

  it("keeps a failed copy error visible when a refresh succeeds", async () => {
    const list = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "knowledge_pack") throw new Error("copy failed");
      return list(command, args);
    });

    render(<App />);
    goTo("Knowledge");
    fireEvent.click(await screen.findByRole("button", { name: /Copy as context/ }));
    expect(await screen.findByText(/copy failed/)).toBeTruthy();

    store.push(statement(3, "Added while away", "proposed"));
    fireEvent.focus(window);
    await screen.findByText("Added while away");
    expect(screen.getByText(/copy failed/)).toBeTruthy();
  });

  // One label per platform in PLATFORMS (crates/mw-cli/src/knowledge.rs). An
  // unknown platform shows its raw identifier, which is what this guards against.
  it.each([
    ["chatgpt", "ChatGPT"],
    ["codex", "Codex"],
    ["claude_chat", "Claude"],
    ["claude_code", "Claude Code"],
    ["waku", "Waku"],
    ["manual", "you"],
    ["some_new_tool", "some_new_tool"]
  ])("labels a statement from %s as from %s", async (platform, label) => {
    store = [{ ...statement(10, `A statement from ${platform}`, "proposed"), platform }];
    render(<App />);
    goTo("Knowledge");
    const row = (await screen.findByText(`A statement from ${platform}`)).closest("li")!;
    expect(row.querySelector(".run-meta")?.textContent).toBe(`preference · from ${label}`);
  });
});
