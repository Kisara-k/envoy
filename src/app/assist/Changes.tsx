// The record of changes: each with its Undo or why it has none, those of one request together, what
// the profile has been, and erasing a recorded text for good.
import { useState } from "react";
import { ChevronDown, History as HistoryIcon, Undo2 } from "lucide-react";
import { api } from "../../core/api";
import { useAssist } from "../../core/assist";
import type { ChangeEntry } from "../../core/assist-types";
import { ago } from "../../core/digest-format";
import { LoadError } from "../digest/Opportunities";
import { Modal } from "./Modal";
import { groups, undoOf, who } from "./text";
import { UndoButton } from "../../theme-kit/ui/UndoButton";
import { Loading, useRecord } from "./useRecord";
import { Values } from "./Values";

const PAGE = 50;

const when = (at: string) => ago(Date.parse(at));

/** Stays in place and focusable once done, so the keyboard is not thrown back to the top. */
function ChangeUndo({
  done,
  label,
  name,
  onClick,
}: {
  done: boolean;
  label?: string;
  name: string;
  onClick: () => void;
}) {
  const busy = useAssist((s) => s.busy);
  return (
    <UndoButton
      label={label}
      aria-label={done ? `${name}: undone` : name}
      aria-disabled={done || busy}
      onClick={() => !done && !busy && onClick()}
    />
  );
}

function Erase({ entry, onClose }: { entry: ChangeEntry; onClose: () => void }) {
  return (
    <Modal title="Erase for good?" onClose={onClose}>
      {(close) => (
        <>
          <p className="dialog-text">
            The recorded text of "{entry.what}" is removed. Neither this change nor another that holds the
            same text can be undone afterwards. This cannot be taken back.
          </p>
          <div className="dialog-foot">
            <button type="button" className="btn ghost" autoFocus onClick={close}>
              Cancel
            </button>
            <button
              type="button"
              className="btn danger"
              onClick={() => {
                close();
                void useAssist.getState().act(() => api.historyErase(entry.id, true));
              }}
            >
              Erase for good
            </button>
          </div>
        </>
      )}
    </Modal>
  );
}

export function ChangeRow({
  entry,
  selected,
  select,
  meta = true,
}: {
  entry: ChangeEntry;
  selected?: boolean;
  select?: (on: boolean) => void;
  meta?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [erasing, setErasing] = useState(false);
  const undo = undoOf([entry]);
  return (
    <li className="change" data-undone={undo !== "open"}>
      <div className="change-head">
        {select &&
          (entry.undoable ? (
            <input
              type="checkbox"
              aria-label={`Select: ${entry.what}`}
              checked={selected ?? false}
              onChange={(e) => select(e.target.checked)}
            />
          ) : (
            <span className="check-gap" />
          ))}
        <div className="change-text">
          <p>{entry.what}</p>
          {meta ? (
            <p className="change-meta">
              {who(entry.origin)}, {when(entry.at)}
              {entry.undoes !== null && ", an undo"}
              {undo === "done" && ", undone"}
            </p>
          ) : (
            undo === "done" && <p className="change-meta">Undone</p>
          )}
          {entry.undoNote && <p className="change-meta">{entry.undoNote}</p>}
        </div>
        {undo !== "none" && (
          <ChangeUndo
            done={undo === "done"}
            name={`Undo: ${entry.what}`}
            onClick={() => void useAssist.getState().undo(() => api.historyUndoChange(entry.id))}
          />
        )}
        <button
          type="button"
          className="btn ghost icon disclose"
          aria-expanded={open}
          aria-label={`Details of: ${entry.what}`}
          data-tooltip="What it was before and after"
          onClick={() => setOpen(!open)}
        >
          <ChevronDown size={16} />
        </button>
      </div>
      {open && (
        <div className="change-detail">
          <Values before={entry.before} after={entry.after} />
          {!entry.erased && (
            <button type="button" className="btn ghost danger" onClick={() => setErasing(true)}>
              Erase for good
            </button>
          )}
        </div>
      )}
      {erasing && <Erase entry={entry} onClose={() => setErasing(false)} />}
    </li>
  );
}

/** What one request changed, inside its card. */
export function RequestChanges({ request }: { request: number }) {
  const record = useRecord(() => api.historyChanges({ request }), `request ${request}`);
  if (record.failed) return <LoadError message={record.failed} retry={record.retry} />;
  if (!record.loaded) return <Loading />;
  return (
    <ul className="changes">
      {record.loaded.map((entry) => (
        <ChangeRow key={entry.id} entry={entry} />
      ))}
    </ul>
  );
}

export function ChangeList() {
  const [limit, setLimit] = useState(PAGE);
  const [selected, setSelected] = useState<number[]>([]);
  const record = useRecord(() => api.historyChanges({ limit }), `all ${limit}`);
  const undo = useAssist((s) => s.undo);

  if (record.failed) return <LoadError message={record.failed} retry={record.retry} />;
  if (!record.loaded) return <Loading />;
  const entries = record.loaded;
  if (entries.length === 0)
    return (
      <div className="empty">
        <HistoryIcon />
        <h2 className="empty-title">No changes yet</h2>
        <p>
          Every change to sources, interests, marks, filters and settings is listed here, yours and the
          Assistant's. Undo takes a change back. If something cannot come back, the change says so.
        </p>
      </div>
    );
  // Only what can still be undone counts as selected.
  const chosen = entries.filter((e) => selected.includes(e.id) && e.undoable).map((e) => e.id);
  const select = (id: number) => (on: boolean) =>
    setSelected((all) => (on ? [...all, id] : all.filter((other) => other !== id)));
  const row = (entry: ChangeEntry, meta: boolean) => (
    <ChangeRow
      key={entry.id}
      entry={entry}
      meta={meta}
      selected={chosen.includes(entry.id)}
      select={select(entry.id)}
    />
  );

  return (
    <>
      {chosen.length > 0 && (
        <div className="selection">
          <span>{chosen.length} selected</span>
          <button type="button" className="btn ghost" onClick={() => setSelected([])}>
            Clear
          </button>
          <button
            type="button"
            className="btn primary"
            onClick={() => {
              setSelected([]);
              void undo(() => api.historyUndoSome(chosen));
            }}
          >
            <Undo2 size={15} />
            Undo selected
          </button>
        </div>
      )}
      <ol className="change-groups">
        {groups(entries).map((group) => {
          const first = group.entries[0];
          const together = group.request !== null && group.entries.length > 1;
          const undoAll = undoOf(group.entries);
          return (
            <li key={group.key} className="change-group">
              {together && (
                <div className="group-head">
                  <div className="change-text">
                    <h3>{first.label}</h3>
                    <p className="change-meta">
                      {who(first.origin)}, {when(first.at)}, {group.entries.length} changes
                      {undoAll === "done" && ", all undone"}
                    </p>
                  </div>
                  {undoAll !== "none" && (
                    <ChangeUndo
                      done={undoAll === "done"}
                      label="Undo all"
                      name={`Undo all changes of: ${first.label}`}
                      onClick={() => void undo(() => api.historyUndoRequest(group.request!))}
                    />
                  )}
                </div>
              )}
              <ul className="changes">{group.entries.map((entry) => row(entry, !together))}</ul>
            </li>
          );
        })}
      </ol>
      {entries.length >= limit && (
        <button type="button" className="btn ghost more" onClick={() => setLimit(limit + PAGE)}>
          Show older changes
        </button>
      )}
    </>
  );
}

export function ProfileHistory() {
  const record = useRecord(() => api.historyProfileVersions(), "profile");
  const busy = useAssist((s) => s.busy);
  if (record.failed) return <LoadError message={record.failed} retry={record.retry} />;
  if (!record.loaded) return <Loading />;
  if (record.loaded.length === 0)
    return (
      <div className="empty">
        <HistoryIcon />
        <h2 className="empty-title">No earlier versions</h2>
        <p>Once the profile is edited, each version is kept here and can be restored.</p>
      </div>
    );
  return (
    <ol className="changes">
      {record.loaded.map((version, index) => (
        <li key={version.change} className="change">
          <div className="change-head">
            <div className="change-text">
              <p>{version.label}</p>
              <p className="change-meta">
                {who(version.origin)}, {when(version.at)}
              </p>
            </div>
            {index === 0 ? (
              <span className="current-mark">Current</span>
            ) : (
              !version.erased && (
                <button
                  type="button"
                  className="btn"
                  aria-label={`Restore the profile from ${when(version.at)}`}
                  aria-disabled={busy}
                  onClick={() =>
                    void useAssist
                      .getState()
                      .undo(() => api.historyRestoreProfile(version.change), "Profile restored.")
                  }
                >
                  Restore
                </button>
              )
            )}
          </div>
          <pre className="version-text" tabIndex={0}>
            {version.erased ? "Erased for good." : version.content || "Empty"}
          </pre>
        </li>
      ))}
    </ol>
  );
}
