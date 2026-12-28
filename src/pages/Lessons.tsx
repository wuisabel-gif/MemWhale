import { Check, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call } from "../api";
import { Empty, PageHead } from "../components/bits";
import type { Lesson, PageProps } from "../types";

export function Lessons({ refreshKey, refresh, overview }: PageProps) {
  const [lessons, setLessons] = useState<Lesson[] | null>(null);
  const [draft, setDraft] = useState("");
  const [pendingOnly, setPendingOnly] = useState(false);
  const [error, setError] = useState("");
  const [loadError, setLoadError] = useState("");
  const latestLoad = useRef(0);

  const load = () => {
    const request = ++latestLoad.current;
    return call<Lesson[]>("list_lessons", pendingOnly ? { pendingOnly: true } : undefined).then(
      (loaded) => {
        if (request !== latestLoad.current) return;
        setLessons(loaded);
        setLoadError("");
      },
      (e) => {
        if (request !== latestLoad.current) return;
        setLoadError(String(e));
      },
    );
  };
  useEffect(() => void load(), [refreshKey, pendingOnly]);

  async function act(command: string, args: Record<string, unknown>) {
    try {
      await call(command, args);
      setError("");
      refresh();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  const saving = useRef(false);

  async function save() {
    if (!draft.trim() || saving.current) return;
    saving.current = true;
    try {
      if (await act("add_lesson", { text: draft })) {
        setDraft((current) => current === draft ? "" : current);
      }
    } finally {
      saving.current = false;
    }
  }

  return (
    <>
      <PageHead title="Lessons">
        Review suggestions from your agents and keep the lessons they use up to date.
      </PageHead>
      <form
        className="composer card"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <label htmlFor="lesson">New lesson</label>
        <textarea
          id="lesson"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
              e.preventDefault();
              if (!e.repeat) void save();
            }
          }}
          placeholder="On this Mac, cargo build needs xcode-select --install before the first build."
          rows={3}
        />
        <div className="composer-foot">
          <span className="muted">Name the program or the error so it matches when it comes back. Ctrl+Enter or Command+Enter saves.</span>
          <button className="button primary" disabled={!draft.trim()} type="submit">
            Save lesson
          </button>
        </div>
      </form>
      {loadError && <p className="error-banner">{loadError}</p>}
      {error && <p className="error-banner">{error}</p>}
      <div className="toolbar lesson-inbox">
        <h2>Memory inbox</h2>
        <div className="segmented" role="group" aria-label="Lesson view">
          {[false, true].map((pending) => (
            <button key={String(pending)} type="button" aria-pressed={pendingOnly === pending}
              onClick={() => {
                if (pending === pendingOnly) return;
                latestLoad.current++;
                setLessons(null);
                setPendingOnly(pending);
              }}>
              {pending ? `Pending${overview ? ` (${overview.pending_lessons})` : ""}` : "All lessons"}
            </button>
          ))}
        </div>
      </div>
      {lessons?.length === 0 && <Empty>{pendingOnly ? "No lessons waiting for review." : "No lessons yet. The first one is the most useful."}</Empty>}
      {lessons?.length === 500 && <p className="muted">Showing the latest 500 lessons in this view.</p>}
      <ul className="lessons">
        {lessons?.map((lesson) => (
          <LessonCard key={`${lesson.id}:${lesson.revision}`} lesson={lesson} act={act} />
        ))}
      </ul>
    </>
  );
}

function LessonCard({ lesson, act }: {
  lesson: Lesson;
  act: (command: string, args: Record<string, unknown>) => Promise<boolean>;
}) {
  const [mode, setMode] = useState<"correct" | "retire" | "delete" | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const { id, revision, approved, status, observations } = lesson;
  const active = status === "active";
  const pending = active && !approved;

  async function submit(action: "approve" | "correct" | "retire" | "delete") {
    if (busy) return;
    setBusy(true);
    const args = action === "correct" ? { id, revision, text: text.trim() } : { id, revision };
    if (await act(`${action}_lesson`, args)) setMode(null);
    setBusy(false);
  }

  return (
    <li className={`lesson card ${pending ? "pending" : ""}`}>
      <div className="lesson-title">
        <strong>#{id}</strong>
        {pending && <strong>Proposed by {lesson.proposed_by || "Unknown agent"}</strong>}
        {!active && <strong>{status === "superseded" ? "Replaced" : status === "expired" ? "Expired" : "Retired"}</strong>}
      </div>
      <p className="lesson-text">{lesson.label}</p>
      <div className="lesson-foot">
        <span className="run-meta">
          {lesson.provenance}
          {lesson.evidence && <> · {lesson.evidence}</>}
        </span>
        {active && !mode && (
          <div className="lesson-actions">
            {pending ? (
              <>
                <button className="button small good" disabled={busy} onClick={() => void submit("approve")} type="button">
                  <Check size={15} aria-hidden="true" /> Approve
                </button>
                <button className="button small danger" type="button" disabled={busy} onClick={() => setMode("delete")}>Reject</button>
              </>
            ) : (
              <>
                <button className="button small" type="button" disabled={busy} onClick={() => {
                  setText(lesson.label.includes("[REDACTED]") ? "" : lesson.label);
                  setMode("correct");
                }}>Correct</button>
                <button className="button small" type="button" disabled={busy} onClick={() => setMode("retire")}>Retire</button>
                <button className="icon-button" type="button" disabled={busy}
                  aria-label={`Delete lesson ${id}`} onClick={() => setMode("delete")}>
                  <Trash2 size={16} />
                </button>
              </>
            )}
          </div>
        )}
      </div>
      {observations && (
        <details className="lesson-evidence">
          <summary>Evidence details</summary>
          <p>Feedback · {observations.helpful} helpful · {observations.doubted} doubted</p>
          <p>Outcomes · {observations.worked} worked · {observations.failed} failed</p>
          <p>Quoted {observations.quoted} times · Delivered {observations.delivered} times. Delivery alone does not establish that a lesson worked.</p>
        </details>
      )}
      {mode && (
        <div className="composer lesson-confirm">
          {mode === "correct" ? (
            <>
              <label htmlFor={`correct-${id}`}>Corrected lesson</label>
              <textarea id={`correct-${id}`} value={text} rows={3} disabled={busy}
                onChange={(event) => setText(event.target.value)} placeholder="Write the replacement without sensitive details." />
              <span className="muted">Save a replacement in your name. The original and its evidence stay in history.</span>
            </>
          ) : (
            <strong>{mode === "retire" ? "Stop suggesting this lesson and keep its evidence?"
              : pending ? "Permanently delete this proposal?" : "Permanently delete this lesson?"}</strong>
          )}
          <div className="lesson-actions">
            <button type="button" className={`button small ${mode === "delete" ? "danger" : "good"}`}
              disabled={busy || (mode === "correct" && (!text.trim() || text.trim() === lesson.label.trim() || text.includes("[REDACTED]")))}
              onClick={() => void submit(mode)}>
              {mode === "correct" ? "Save correction" : mode === "retire" ? "Confirm retirement" : "Delete for good"}
            </button>
            <button type="button" className="button small" disabled={busy} onClick={() => setMode(null)}>
              {mode === "delete" ? "Keep" : "Cancel"}
            </button>
          </div>
        </div>
      )}
    </li>
  );
}
