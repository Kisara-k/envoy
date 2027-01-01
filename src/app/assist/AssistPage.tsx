// The Assistant's page: its requests, the record of changes and what the profile has been.
import { useEffect, useRef, useState } from "react";
import { api } from "../../core/api";
import { useAssist, type AssistTab } from "../../core/assist";
import { useDigest } from "../../core/digest";
import type { Keep } from "../../core/assist-types";
import { toast } from "../../theme-kit/ui/toast";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { openModels } from "../digest/Models";
import { ChangeList, ProfileHistory } from "./Changes";
import { Modal } from "./Modal";
import { Requests } from "./Requests";
import { Values } from "./Values";
import { Notice } from "../../theme-kit/ui/Notice";

const TABS: { value: AssistTab; label: string }[] = [
  { value: "requests", label: "Requests" },
  { value: "changes", label: "Changes" },
  { value: "profile", label: "Profile history" },
];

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

/** Says what an undo did. It stays until dismissed when something could not be undone. */
function useReport() {
  const report = useAssist((s) => s.report);
  useEffect(() => {
    if (!report) return;
    toast([report.title, ...report.lines].join("\n"), report.lines.length > 0 ? "error" : "success");
    useAssist.setState({ report: null });
  }, [report]);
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
            <button type="button" className="btn ghost dialog-later" onClick={close}>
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
  useReport();

  return (
    <div className="page">
      <div className="page-grid narrow">
        <main className="pane card flush brief assist">
          <header className="page-head">
            <div>
              <h2>Assistant</h2>
              <p className="secondary">
                Undo takes a change back. If something cannot come back, the change says so.
              </p>
            </div>
            <ToggleBar
              aria-label="Show"
              value={tab}
              options={TABS}
              onChange={(next) => useAssist.setState({ tab: next })}
            />
          </header>
          {problem && (
            <Notice
              kind="warn"
              action={
                <button
                  type="button"
                  className="btn"
                  onClick={() => {
                    openModels();
                    useAssist.getState().close();
                  }}
                >
                  Choose one in Models
                </button>
              }
            >
              {problem}
            </Notice>
          )}
          {tab === "requests" ? <Requests /> : tab === "changes" ? <ChangeList /> : <ProfileHistory />}
        </main>
      </div>
      <ConflictDialog />
    </div>
  );
}
