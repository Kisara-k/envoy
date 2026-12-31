import { useEffect, useRef, useState } from "react";
import { Check, CircleAlert, LoaderCircle, Plus, X } from "lucide-react";
import { api } from "../core/api";
import { useMail } from "../core/store";
import { messageOf } from "../core/types";
import { useUnsaved } from "../core/unsaved";
import { toneOf } from "../design/tones";

const CONSOLE = "https://console.cloud.google.com/auth/overview";

export function AccountsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const s = useMail();
  const [text, setText] = useState("");
  const [secret, setSecret] = useState("");
  const [editing, setEditing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);

  useUnsaved(text !== "" || secret !== "" || s.signingIn);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  const showClientForm = !s.clientReady || editing;
  const isJson = text.trim().startsWith("{");

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await s.saveClient(text, isJson ? null : secret || null);
      setText("");
      setSecret("");
      setEditing(false);
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setSaving(false);
    }
  };

  const connect = async (hint: string | null) => {
    setError(null);
    try {
      await s.connect(hint);
    } catch (err) {
      setError(messageOf(err));
    }
  };

  const remove = async (id: string) => {
    setError(null);
    try {
      await s.removeAccount(id);
    } catch (err) {
      setError(messageOf(err));
    } finally {
      setRemoving(null);
    }
  };

  return (
    <dialog
      ref={ref}
      className="dialog"
      aria-labelledby="accounts-title"
      onClose={() => {
        if (s.signingIn) void s.cancelConnect();
        setRemoving(null);
        setError(null);
        onClose();
      }}
    >
      <div className="dialog-head">
        <h2 id="accounts-title">Accounts</h2>
        <button className="btn ghost icon" aria-label="Close" onClick={() => ref.current?.close()}>
          <X size={17} />
        </button>
      </div>

      <div className="section">
        <h3>
          Google access
          {s.clientReady && !editing && (
            <span className="ok">
              <Check size={14} /> Ready
            </span>
          )}
        </h3>
        {showClientForm ? (
          <form className="section" onSubmit={(e) => void save(e)}>
            <p>
              Envoy signs in to Gmail through a Google Cloud project that belongs to you. You set it up once,
              and it works for all your accounts.
            </p>
            <ol className="steps">
              <li>
                Open the{" "}
                <button type="button" className="link" onClick={() => void api.openLink(CONSOLE)}>
                  Google Auth Platform
                </button>
                , create a project and enable the <b>Gmail API</b>.
              </li>
              <li>
                Under <b>Audience</b> choose <b>External</b>, then <b>Publish app</b> so sign-ins do not
                expire weekly.
              </li>
              <li>
                Under <b>Clients</b> create a client of type <b>Desktop app</b> and download its JSON.
              </li>
            </ol>
            <label className="field">
              Paste the downloaded JSON, or the client ID
              <textarea
                className="input client-json"
                value={text}
                onChange={(e) => setText(e.target.value)}
                spellCheck={false}
                autoComplete="off"
                placeholder='{"installed":{"client_id":"...apps.googleusercontent.com", ...}}'
              />
            </label>
            {text.trim() !== "" && !isJson && (
              <label className="field">
                Client secret
                <input
                  className="input"
                  type="password"
                  value={secret}
                  onChange={(e) => setSecret(e.target.value)}
                  autoComplete="off"
                />
              </label>
            )}
            <div className="form-row">
              <button className="btn primary" disabled={saving || text.trim() === ""}>
                Save
              </button>
              {editing && (
                <button type="button" className="btn ghost" onClick={() => setEditing(false)}>
                  Cancel
                </button>
              )}
            </div>
          </form>
        ) : (
          <div className="form-row">
            <p className="grow secondary">Your OAuth client is stored in Windows Credential Manager.</p>
            <button className="btn ghost" onClick={() => setEditing(true)}>
              Replace
            </button>
          </div>
        )}
      </div>

      <div className="section">
        <h3>Gmail accounts</h3>
        {s.accounts.length === 0 && <p>No account is connected yet.</p>}
        <ul className="account-list">
          {s.accounts.map((a) => (
            <li className="account" key={a.id}>
              <span className="account-name with-mark">
                <span className="dot" data-mark style={{ background: toneOf(s.accounts, a.id) }} />
                <span className="account-lines">
                  <span className="truncate">{a.email}</span>
                  {a.needsSignIn && <small>Sign-in has expired or was withdrawn.</small>}
                </span>
              </span>
              {a.needsSignIn && (
                <button className="btn" disabled={s.signingIn} onClick={() => void connect(a.email)}>
                  Sign in again
                </button>
              )}
              {removing === a.id ? (
                <>
                  <button className="btn ghost" onClick={() => setRemoving(null)}>
                    Keep
                  </button>
                  <button className="btn danger" onClick={() => void remove(a.id)}>
                    Remove from Envoy
                  </button>
                </>
              ) : (
                <button className="btn ghost danger" disabled={s.signingIn} onClick={() => setRemoving(a.id)}>
                  Remove
                </button>
              )}
            </li>
          ))}
        </ul>
        {s.signingIn ? (
          <div className="notice" role="status">
            <LoaderCircle className="spin" aria-hidden />
            <p>Finish signing in with Google in your browser.</p>
            <button className="btn ghost" onClick={() => void s.cancelConnect()}>
              Cancel
            </button>
          </div>
        ) : (
          <div className="form-row">
            <button className="btn primary" disabled={!s.clientReady} onClick={() => void connect(null)}>
              <Plus size={16} />
              Add account
            </button>
            {!s.clientReady && <p className="secondary">Set up Google access first.</p>}
          </div>
        )}
        {error && (
          <div className="notice danger" role="alert">
            <CircleAlert />
            <p>{error}</p>
          </div>
        )}
      </div>
    </dialog>
  );
}
