/**
 * MemoryWhale capture for the Pi coding agent.
 *
 * After each `bash` tool call, hands the command, its output, and its exit
 * code to `mw-remember --from-hook pi`, which stores them in the local
 * MemoryWhale database. It never changes the result, and a missing or failing
 * `mw-remember` is ignored so Pi is unaffected.
 *
 * Install: copy this file to ~/.pi/agent/extensions/memorywhale.ts
 * Remove:  delete that file.
 */
import { spawn } from "node:child_process";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const WAIT_MS = 3000;

export default function (pi: ExtensionAPI) {
	pi.on("tool_result", (event, ctx) => {
		if (event.toolName !== "bash") return;
		const payload = JSON.stringify({
			toolName: event.toolName,
			input: event.input,
			structuredContent: event.structuredContent,
			content: event.content,
			isError: event.isError,
			cwd: ctx.cwd,
		});
		// Wait for the write so a one-shot `pi -p` run does not exit first,
		// but never longer than WAIT_MS.
		return new Promise<void>((resolve) => {
			const done = () => resolve();
			try {
				const child = spawn("mw-remember", ["--from-hook", "pi"], {
					stdio: ["pipe", "ignore", "ignore"],
				});
				const timer = setTimeout(done, WAIT_MS);
				child.on("error", done);
				child.on("close", () => {
					clearTimeout(timer);
					done();
				});
				child.stdin.on("error", () => {});
				child.stdin.end(payload);
			} catch {
				done();
			}
		});
	});
}
