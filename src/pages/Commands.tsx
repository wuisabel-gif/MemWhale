import { Search as SearchIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { call } from "../api";
import { Empty, PageHead, RunRow } from "../components/bits";
import type { PageProps, Run } from "../types";

const day = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric", year: "numeric" });

export function Commands({ refreshKey, openRun }: PageProps) {
  const [failuresOnly, setFailuresOnly] = useState(false);
  const [query, setQuery] = useState("");
  const [runs, setRuns] = useState<Run[] | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    // Drop rows and errors from the superseded filter now; null (not []) keeps
    // the empty state hidden while the debounced request is in flight.
    setRuns(null);
    setError("");
  }, [query, failuresOnly]);

  useEffect(() => {
    let stale = false;
    const timer = window.setTimeout(() => {
      call<Run[]>("list_runs", { query, failuresOnly, limit: 300 }).then(
        (next) => !stale && (setRuns(next), setError("")),
        (e) => !stale && setError(String(e))
      );
    }, 150);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [query, failuresOnly, refreshKey]);

  // Group by calendar day, newest first, like the web dashboard.
  const days = useMemo(() => {
    // Key by the full local calendar date (year included) so the same weekday
    // and date in another year never shares a group or a React key.
    const groups = new Map<string, { label: string; runs: Run[] }>();
    for (const run of runs ?? []) {
      const parsed = new Date(run.created_at.includes("T") ? run.created_at : `${run.created_at.replace(" ", "T")}Z`);
      const undated = Number.isNaN(parsed.getTime());
      const key = undated
        ? "undated"
        : `${parsed.getFullYear()}-${parsed.getMonth() + 1}-${parsed.getDate()}`;
      let group = groups.get(key);
      if (!group) {
        group = { label: undated ? "Undated" : day.format(parsed), runs: [] };
        groups.set(key, group);
      }
      group.runs.push(run);
    }
    return [...groups.entries()];
  }, [runs]);

  return (
    <>
      <PageHead title="Commands">What ran, where, by whom, and how it ended. Open one to see its output and what ran next.</PageHead>
      <div className="toolbar">
        <div className="segmented" role="group" aria-label="Show">
          <button aria-pressed={!failuresOnly} onClick={() => setFailuresOnly(false)} type="button">
            All
          </button>
          <button aria-pressed={failuresOnly} onClick={() => setFailuresOnly(true)} type="button">
            Failures
          </button>
        </div>
        <label className="filter-field">
          <SearchIcon size={16} aria-hidden="true" />
          <span className="sr-only">Filter commands</span>
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by command, error, folder…"
            spellCheck={false}
          />
        </label>
      </div>
      {error && <p className="error-banner">{error}</p>}
      {runs !== null && runs.length === 0 && (
        <Empty>{query || failuresOnly ? "No commands match." : "No commands yet. Run `mw integrate claude` to start."}</Empty>
      )}
      {days.map(([key, { label, runs: group }]) => (
        <section className="day" key={key}>
          <h2 className="day-label">
            {label} <span>{group.length}</span>
          </h2>
          <div className="run-list card">
            {group.map((run) => (
              <RunRow key={run.id} run={run} onOpen={openRun} />
            ))}
          </div>
        </section>
      ))}
    </>
  );
}
