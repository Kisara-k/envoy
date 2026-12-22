// The Assistant's page: its requests, the record of changes and what the profile has been.
import { useEffect, useRef, useState } from "react";
import { Check, X } from "lucide-react";
import { api } from "../../core/api";
import { useAssist, type AssistTab } from "../../core/assist";
import { useDigest } from "../../core/digest";
import type { Keep } from "../../core/assist-types";
import { openModels } from "../digest/Models";
import { ChangeList, ProfileHistory } from "./Changes";
import { Modal } from "./Modal";
import { Requests } from "./Requests";
import { Values } from "./Values";

const TABS: [AssistTab, string][] = [
  ["requests", "Requests"],
  ["changes", "Changes"],
  ["profile", "Profile history"],
];

const REPORT_FOR = 7000;

/** What the Assistant's task says is missing, such as a model. */
function useModelProblem() {
  const overview = useDigest((s) => s.overview);
  const [problem, setProblem] = useState<string | null>(null);
  const asked = useRef(0);
  // A new overview follows every change made on the Models page.
  useEffect(() => {
    const mine = ++asked.current;
    api.modelsUi("get", {}).then(
      (data) => {
        if (mine === asked.current)
          setProblem(data?.tasks["envoy.assistant"]?.resolved?.problem?.message ?? null);
      },
      () => {},
    );
  }, [overview]);
  return problem;
}

/** What an undo did. It goes away by itself unless there is something to read. */
function ReportNotice() {
  const report = useAssist((s) => s.report);
  useEffect(() => {
    if (!report || report.lines.length > 0) return;
    const timer = window.setTimeout(() => useAssist.setState({ report: null }), REPORT_FOR);
    return () => window.clearTimeout(timer);
  }, [report]);
  return (
    <div role="status">
      {report && (
        <div className="notice glass report">
          <Check className="icon" size={17} />
          <div>
            <p>{report.title}</p>
            {report.lines.map((line) => (
              <p key={line} className="muted">
                {line}
              </p>
            ))}
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="Dismiss"
            onClick={() => useAssist.setState({ report: null })}
          >
            <X size={16} />
          </button>
        </div>
      )}
    </div>
  );
}

function ConflictDialog() {
  const conflict = useAssist((s) => s.conflicts[0]);
  const left = useAssist((s) => s.conflicts.length);
  // Closing through the element hands focus back; the choice is under way by then.
  const choose = (keep: Keep, close: () => void) => {
    void useAssist.getState().keep(keep);
    close();
  };
  if (!conflict) return null;
  return (
    <Modal
      key={conflict.change}
      title="Changed again since"
      onClose={() => {
        // Closed without a choice: what is there stays. A choice moves on by itself.
        const { busy, conflicts } = useAssist.getState();
        if (!busy && conflicts[0] === conflict) useAssist.setState({ conflicts: [] });
      }}
    >
      {(close) => (
        <>
          <p className="dialog-text">
            This was changed after the change you are undoing. Which should stay?
            {left > 1 && ` (${left} to decide)`}
          </p>
          <Values before={conflict.current} after={conflict.wanted} names={["Now", "After undo"]} />
          <div className="dialog-foot">
            <button type="button" className="btn quiet dialog-later" onClick={close}>
              Decide later
            </button>
            <button type="button" className="btn" autoFocus onClick={() => choose("current", close)}>
              Keep what is there now
            </button>
            <button type="button" className="btn primary" onClick={() => choose("wanted", close)}>
              Put the earlier one back
            </button>
          </div>
        </>
      )}
    </Modal>
  );
}

export function AssistPage() {
  const tab = useAssist((s) => s.tab);
  const problem = useModelProblem();

  return (
    <div className="page">
      <div className="page-grid narrow">
        <main className="pane glass brief assist">
          <header className="page-head">
            <div>
              <h2>Assistant</h2>
              <p className="muted">Every change can be undone.</p>
            </div>
            <div className="choice" role="group" aria-label="Show">
              {TABS.map(([name, label]) => (
                <button
                  key={name}
                  type="button"
                  aria-pressed={tab === name}
                  onClick={() => useAssist.setState({ tab: name })}
                >
                  {label}
                </button>
              ))}
            </div>
          </header>
          {problem && (
            <p className="model-problem">
              {problem}{" "}
              <button
                type="button"
                className="link"
                onClick={() => {
                  openModels();
                  useAssist.getState().close();
                }}
              >
                Choose one in Models
              </button>
            </p>
          )}
          {tab === "requests" ? <Requests /> : tab === "changes" ? <ChangeList /> : <ProfileHistory />}
        </main>
      </div>
      <ReportNotice />
      <ConflictDialog />
    </div>
  );
}
