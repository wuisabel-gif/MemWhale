/**
 * MemoryWhale for the Pi coding agent.
 *
 * Before each `bash` tool call, asks `mw-remember --before-hook pi` whether a
 * lesson you saved names text in the command. If one does, the call is
 * stopped once and the lesson is given to the model as the reason; the same
 * command sent again runs.
 *
 * After each `bash` tool call, hands the command, its output, and its exit
 * code to `mw-remember --from-hook pi`, which stores them in the local
 * MemoryWhale database.
 *
 * A missing, slow, or failing `mw-remember` is ignored, so Pi is unaffected.
 *
 * Install: copy this file to ~/.pi/agent/extensions/memorywhale.ts
 * Remove:  delete that file.
 */
import { spawn } from "node:child_process";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const WAIT_MS = 3000;

/** Run `mw-remember <args>` with `payload` on stdin; its stdout, or "" on any failure. */
function remember(args: string[], payload: unknown): Promise<string> {
	return new Promise((resolve) => {
		let out = "";
		const done = () => resolve(out);
		try {
			const child = spawn("mw-remember", args, { stdio: ["pipe", "pipe", "ignore"] });
			// Too slow: give up on it and stop it, so Pi neither waits nor is
			// kept from exiting by a stuck child.
			const timer = setTimeout(() => {
				out = "";
				child.kill("SIGKILL");
				child.stdin.destroy();
				child.stdout.destroy();
				child.unref();
				done();
			}, WAIT_MS);
			child.stdout.on("data", (chunk) => {
				out += chunk;
			});
			child.on("error", done);
			child.on("close", () => {
				clearTimeout(timer);
				done();
			});
			child.stdin.on("error", () => {});
			child.stdin.end(JSON.stringify(payload));
		} catch {
			done();
		}
	});
}

// Pi's shell tools. Its powershell tool is built from the same shell tool definition as bash, so
// both take `input.command` and report `exit_code` and `output` in `structuredContent`.
const SHELL_TOOLS = new Set(["bash", "powershell"]);

export default function (pi: ExtensionAPI) {
	// Calls this extension stopped: they never ran, so they are not recorded.
	const stopped = new Set<string>();

	pi.on("tool_call", async (event, ctx) => {
		if (!SHELL_TOOLS.has(event.toolName)) return;
		const answer = await remember(["--before-hook", "pi"], {
			toolName: event.toolName,
			input: event.input,
			cwd: ctx.cwd,
		});
		try {
			const decision = JSON.parse(answer).hookSpecificOutput;
			if (decision?.permissionDecision === "deny") {
				stopped.add(event.toolCallId);
				return { block: true, reason: String(decision.permissionDecisionReason ?? "Stopped by MemoryWhale") };
			}
		} catch {
			// No answer means nothing to say.
		}
	});

	// Waits for the write so a one-shot `pi -p` run does not exit first.
	pi.on("tool_result", async (event, ctx) => {
		if (!SHELL_TOOLS.has(event.toolName) || stopped.delete(event.toolCallId)) return;
		await remember(["--from-hook", "pi"], {
			toolName: event.toolName,
			input: event.input,
			structuredContent: event.structuredContent,
			content: event.content,
			isError: event.isError,
			cwd: ctx.cwd,
		});
	});
}
