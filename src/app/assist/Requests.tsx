// The requests to the Assistant, newest first: how far each got, what it needs from the owner, and
// what it changed.
import { useEffect, useRef, useState } from "react";
import {
  Check,
  CircleAlert,
  CircleHelp,
  Clock,
  LoaderCircle,
  MessagesSquare,
  ShieldQuestion,
  Square,
  Undo2,
} from "lucide-react";
import { api } from "../../core/api";
import { needsOwner, useAssist } from "../../core/assist";
import type { RequestView } from "../../core/assist-types";
import { ago } from "../../core/digest-format";
import { useUnsaved } from "../../core/unsaved";
import { LoadError } from "../digest/Opportunities";
import { RequestChanges } from "./Changes";
import { STATES, who } from "./text";
import { Loading } from "./useRecord";

const EXAMPLES = [
  "Drop the noisy feeds",
  "What did I miss while I was away?",
  "Show me only contests I can enter alone",
  "Move the brief to 7",
];

const ICONS = {
  waiting: <Clock size={13} />,
  working: <LoaderCircle className="spin" size={13} aria-hidden />,
  needs_answer: <CircleHelp size={13} />,
  needs_approval: <ShieldQuestion size={13} />,
  review_ready: <Check size={13} />,
  done: <Check size={13} />,
  stopped: <CircleAlert size={13} />,
};

function Question({ request, act }: { request: RequestView; act: (c: () => Promise<unknown>) => void }) {
  const [text, setText] = useState("");
  useUnsaved(text.trim() !== "");
  const question = request.question!;
  const answer = (value: string) => act(() => api.assistAnswer(request.id, question.id, value));

  if (question.kind === "approval")
    return (
      <div className="ask-owner approval">
        <p>{question.text}</p>
        <div className="answers">
          <button type="button" className="btn primary" onClick={() => answer("yes")}>
            Approve
          </button>
          <button type="button" className="btn" onClick={() => answer("no")}>
            Decline
          </button>
        </div>
      </div>
    );
  return (
    <div className="ask-owner">
      <p>{question.text}</p>
      {question.options.length > 0 && (
        <div className="answers">
          {question.options.map((option) => (
            <button key={option} type="button" className="btn" onClick={() => answer(option)}>
              {option}
            </button>
          ))}
        </div>
      )}
      <form
        className="line-form"
        onSubmit={(e) => {
          e.preventDefault();
          if (text.trim()) answer(text);
        }}
      >
        <input
          className="input"
          value={text}
          aria-label={`Answer to: ${question.text}`}
          placeholder={question.options.length > 0 ? "Or type something else" : "Type your answer"}
          onChange={(e) => setText(e.target.value)}
        />
        <button type="submit" className="btn primary" disabled={!text.trim()}>
          Answer
        </button>
      </form>
    </div>
  );
}

function Card({ request, newest }: { request: RequestView; newest: boolean }) {
  const [showChanges, setShowChanges] = useState(false);
  const [adding, setAdding] = useState(false);
  const [more, setMore] = useState("");
  useUnsaved(adding && more.trim() !== "");
  const [stopping, setStopping] = useState(false);
  const card = useRef<HTMLLIElement>(null);
  const reveal = useAssist((s) => s.reveal);
  const busy = useAssist((s) => s.busy);
  const { state, changes, undone, erased, journal } = request;
  const running = state === "working" || state === "waiting";

  useEffect(() => {
    if (reveal !== request.id) return;
    card.current?.scrollIntoView({ block: "nearest" });
    card.current?.focus({ preventScroll: true });
    useAssist.setState({ reveal: null });
  }, [reveal, request.id]);

  // The button that was pressed often goes away with the state it belonged to.
  const act = async (command: () => Promise<unknown>) => {
    await useAssist.getState().act(command);
    requestAnimationFrame(() => {
      if (document.activeElement === document.body) card.current?.focus({ preventScroll: true });
    });
  };
  const stop = async () => {
    setStopping(true);
    await act(() => api.assistCancel(request.id));
  };
  useEffect(() => {
    if (state !== "working") setStopping(false);
  }, [state]);

  const allUndone = changes > 0 && undone >= changes;
  const working = state === "working";

  return (
    <li className="request" data-state={state} data-newest={newest} ref={card} tabIndex={-1}>
      <header>
        <h3>{request.text}</h3>
        <p className="request-meta">
          <span className="state">
            {ICONS[state]}
            {STATES[state]}
          </span>
          <span>{ago(Date.parse(request.updated))}</span>
          {request.origin !== "owner" && <span>From {who(request.origin)}</span>}
        </p>
      </header>

      {request.followUps.map((f) => (
        <p key={f.at + f.text} className="follow-up">
          <span>Added</span>
          {f.text}
        </p>
      ))}

      {(working || state === "stopped" || needsOwner(request)) && request.progress.length > 0 && (
        <ul className="progress" aria-label="Done so far">
          {request.progress.slice(-4).map((line, i) => (
            <li key={`${i} ${line}`}>{line}</li>
          ))}
        </ul>
      )}
      {working && request.stepsDone > 0 && (
        <p className="steps-done">
          {request.stepsDone} {request.stepsDone === 1 ? "step" : "steps"} finished
        </p>
      )}

      {request.summary && (state === "done" || state === "review_ready") && (
        <p className="summary">{request.summary}</p>
      )}
      {request.answer && !running && <p className="answer">{request.answer}</p>}
      {state === "stopped" && request.error && <p className="stopped-why">{request.error.message}</p>}
      {request.question && <Question request={request} act={(c) => void act(c)} />}

      <div className="request-foot">
        {changes > 0 && journal !== null ? (
          <button
            type="button"
            className="link"
            aria-expanded={showChanges}
            onClick={() => setShowChanges(!showChanges)}
          >
            {changes} {changes === 1 ? "change" : "changes"}
            {allUndone ? ", all undone" : undone > 0 ? `, ${undone} undone` : ""}
            {erased > 0 && `, ${erased} erased for good`}
          </button>
        ) : (
          (state === "done" || state === "stopped") && <span className="secondary">Nothing to undo</span>
        )}
        <span className="grow" />
        {changes > 0 && journal !== null && (allUndone || changes > undone + erased) && (
          <button
            type="button"
            className="btn undo"
            aria-disabled={allUndone || busy || working}
            data-tooltip={working ? "Stop it first, or wait until it finishes" : undefined}
            onClick={() =>
              !allUndone &&
              !busy &&
              !working &&
              void useAssist.getState().undo(() => api.historyUndoRequest(journal))
            }
          >
            <Undo2 size={15} />
            {allUndone ? "Undone" : changes === 1 ? "Undo" : undone > 0 ? "Undo the rest" : "Undo all"}
          </button>
        )}
        {state === "stopped" && (
          <button
            type="button"
            className="btn primary"
            onClick={() => void act(() => api.assistResume(request.id))}
          >
            Continue
          </button>
        )}
        {!needsOwner(request) && (
          <button
            type="button"
            className="btn ghost"
            aria-expanded={adding}
            onClick={() => setAdding(!adding)}
          >
            Add to this
          </button>
        )}
        {(running || needsOwner(request)) && (
          <button type="button" className="btn ghost" disabled={stopping} onClick={() => void stop()}>
            <Square size={13} />
            {stopping && working ? "Stopping" : "Stop"}
          </button>
        )}
      </div>

      {adding && !needsOwner(request) && (
        <form
          className="line-form"
          onSubmit={(e) => {
            e.preventDefault();
            if (!more.trim()) return;
            void act(() => api.assistFollowUp(request.id, more)).then(() => {
              setMore("");
              setAdding(false);
            });
          }}
        >
          <input
            className="input"
            autoFocus
            value={more}
            aria-label={`Add to the request: ${request.text}`}
            placeholder="Say something more about this request"
            onChange={(e) => setMore(e.target.value)}
          />
          <button type="submit" className="btn" disabled={!more.trim()}>
            Add
          </button>
        </form>
      )}

      {showChanges && journal !== null && <RequestChanges request={journal} />}
    </li>
  );
}

export function Requests() {
  const requests = useAssist((s) => s.requests);
  const failed = useAssist((s) => s.requestsError);
  const limit = useAssist((s) => s.limit);

  if (failed) return <LoadError message={failed} retry={() => void useAssist.getState().load()} />;
  if (!requests) return <Loading />;
  if (requests.length === 0)
    return (
      <div className="empty">
        <MessagesSquare />
        <h2 className="empty-title">No requests yet</h2>
        <p>Type above what you want done or what you want to know. Try one of these:</p>
        <div className="examples">
          {EXAMPLES.map((example) => (
            <button
              key={example}
              type="button"
              className="btn"
              onClick={() => {
                useAssist.setState({ draft: example });
                document.getElementById("ask")?.focus();
              }}
            >
              {example}
            </button>
          ))}
        </div>
      </div>
    );
  return (
    <>
      <ol className="requests">
        {requests.map((request, i) => (
          <Card key={request.id} request={request} newest={i === 0} />
        ))}
      </ol>
      {requests.length >= limit && (
        <button type="button" className="btn ghost more" onClick={() => useAssist.getState().older()}>
          Show older requests
        </button>
      )}
    </>
  );
}
