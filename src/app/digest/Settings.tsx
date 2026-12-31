import { useEffect, useState } from "react";
import { CircleCheck, UsersRound } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import type { KeyName, KeyStatus, Settings as SettingsData } from "../../core/digest-types";
import { useMail } from "../../core/store";
import { messageOf } from "../../core/types";
import { useUnsaved } from "../../core/unsaved";
import { AppearanceSettings } from "../../theme-kit/ui/AppearanceSettings";
import { FieldRow } from "../../theme-kit/ui/FieldRow";
import { NumberField } from "../../theme-kit/ui/NumberField";
import { TimeField } from "../../theme-kit/ui/TimeField";
import { Models, ModelNote } from "./Models";

const KEYS: [KeyName, string, string, string][] = [
  ["x", "X API bearer token", "Only for X sources. X bills you for each post read.", "Bearer token"],
  [
    "reddit",
    "Reddit API client",
    "Only for Reddit sources. Written as client-id:client-secret.",
    "id:secret",
  ],
];

function Key({
  name,
  title,
  text,
  hint,
  stored,
  changed,
}: {
  name: KeyName;
  title: string;
  text: string;
  hint: string;
  stored: boolean;
  changed: () => void;
}) {
  const [value, setValue] = useState("");
  useUnsaved(value !== "");
  const [busy, setBusy] = useState(false);
  const store = async (next: string) => {
    setBusy(true);
    try {
      await api.setKey(name, next);
      setValue("");
      changed();
    } catch (error) {
      say(error);
    }
    setBusy(false);
  };
  return (
    <div className="key">
      <div className="key-name">
        <b>{title}</b>
        <span className="secondary">{text}</span>
      </div>
      {stored ? (
        <div className="form-row">
          <span className="ok">
            <CircleCheck size={14} />
            Stored
          </span>
          <button className="btn ghost danger" disabled={busy} onClick={() => void store("")}>
            Remove
          </button>
        </div>
      ) : (
        <form
          className="form-row"
          onSubmit={(e) => {
            e.preventDefault();
            if (value.trim()) void store(value);
          }}
        >
          <input
            className="input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            aria-label={title}
            placeholder={hint}
            value={value}
            onChange={(e) => setValue(e.target.value)}
          />
          <button className="btn" disabled={busy || !value.trim()}>
            Store
          </button>
        </form>
      )}
    </div>
  );
}

/** The fields edited here: what a save sends, and what a change made elsewhere must not replace. */
function edited(saved: SettingsData, draft: SettingsData): Partial<SettingsData> {
  const names = Object.keys(draft) as (keyof SettingsData)[];
  return Object.fromEntries(names.filter((k) => draft[k] !== saved[k]).map((k) => [k, draft[k]]));
}

/** The section that holds each setting, for a program that asks to see one. */
const SECTIONS: Record<string, string> = {
  readOnly: "safety",
  agentAccess: "agents",
  profile: "interests",
  briefTime: "schedule",
  collectEveryMin: "schedule",
  judgeLimit: "schedule",
  xDailyReads: "schedule",
  keepDays: "schedule",
  keepInTray: "running",
  autostart: "running",
  notify: "running",
  models: "models",
  x: "keys",
  reddit: "keys",
};

export function Settings({
  onAccounts,
  reveal,
  onRevealed,
}: {
  onAccounts: () => void;
  /** A setting to bring into view, once the page has loaded. */
  reveal: string | null;
  onRevealed: () => void;
}) {
  const reload = useDigest((s) => s.reload);
  const version = useDigest((s) => s.settingsVersion);
  const [form, setForm] = useState<{ saved: SettingsData; draft: SettingsData } | null>(null);
  const [keys, setKeys] = useState<KeyStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  const patch = form ? edited(form.saved, form.draft) : {};
  const dirty = Object.keys(patch).length > 0;
  useUnsaved(dirty);

  const loadKeys = () => api.keyStatus().then(setKeys, say);
  // Read again after a change made anywhere; fields being edited here keep their text.
  useEffect(() => {
    api
      .getSettings()
      .then(
        (next) =>
          setForm((f) => ({ saved: next, draft: { ...next, ...(f ? edited(f.saved, f.draft) : {}) } })),
        say,
      );
    void loadKeys();
  }, [version]);

  const loaded = form !== null;
  useEffect(() => {
    if (!loaded || !reveal) return;
    const section = SECTIONS[reveal];
    if (section) document.getElementById(section)?.scrollIntoView({ block: "start" });
    onRevealed();
  }, [loaded, reveal, onRevealed]);

  if (!form) return <div className="page" aria-busy="true" />;
  const { saved, draft } = form;
  const setDraft = (next: SettingsData) => setForm({ saved, draft: next });
  const set = <K extends keyof SettingsData>(key: K, value: SettingsData[K]) => {
    setDraft({ ...draft, [key]: value });
    setDone(false);
  };
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const next = await api.saveSettings(patch);
      setForm({ saved: next, draft: next });
      setDone(true);
      useMail.setState({ readOnly: next.readOnly });
      void reload();
    } catch (err) {
      setError(messageOf(err));
    }
  };
  const number = (
    key: "collectEveryMin" | "judgeLimit" | "xDailyReads" | "keepDays",
    label: string,
    unit: string,
    tip: string,
  ) => (
    <FieldRow label={label} htmlFor={key} note={tip}>
      <NumberField
        id={key}
        className="amount"
        min={0}
        unit={unit}
        value={draft[key]}
        onChange={(value) => set(key, value)}
      />
    </FieldRow>
  );
  const toggle = (
    key: "keepInTray" | "autostart" | "notify" | "readOnly" | "agentAccess",
    label: string,
    text: string,
  ) => (
    <label className="toggle">
      <input
        type="checkbox"
        role="switch"
        className="switch"
        checked={draft[key]}
        aria-label={label}
        onChange={(e) => set(key, e.target.checked)}
      />
      <span>
        <b>{label}</b>
        <small className="secondary">{text}</small>
      </span>
    </label>
  );

  return (
    <div className="page">
      <div className="page-grid narrow">
        <main className="pane card flush brief">
          <header className="page-head">
            <div>
              <h2>Settings</h2>
            </div>
          </header>

          <form className="settings" onSubmit={(e) => void save(e)}>
            <section className="brief-section" id="safety">
              <h3>Safety</h3>
              {toggle(
                "readOnly",
                "Read-only mode",
                "Envoy only reads. It does not mark mail as read, star, archive or delete it, and it does not send WhatsApp messages.",
              )}
            </section>

            <section className="brief-section" id="interests">
              <h3>What you care about</h3>
              <p className="secondary note">
                Written in your own words: what you work on, what you want to hear about, what you do not.
                Envoy sends this with every story it judges, so it decides what reaches you.
              </p>
              <ModelNote />
              <textarea
                className="input profile"
                aria-label="Your interests"
                value={draft.profile}
                rows={7}
                placeholder={
                  "For example:\nI am a final-year student building AI agents that run on my own machine.\nI care about: local models, agent tooling, developer tools.\nI do not care about: funding news, crypto."
                }
                onChange={(e) => set("profile", e.target.value)}
              />
            </section>

            <section className="brief-section" id="schedule">
              <h3>Schedule and limits</h3>
              <div className="setting-rows field-rows">
                <FieldRow label="Brief written at" htmlFor="briefTime">
                  <TimeField
                    id="briefTime"
                    value={draft.briefTime}
                    onChange={(time) => set("briefTime", time)}
                  />
                </FieldRow>
                {number(
                  "collectEveryMin",
                  "Check sources every",
                  "min",
                  "How often Envoy looks for sources that are due",
                )}
                {number(
                  "judgeLimit",
                  "Judge at most",
                  "stories a day",
                  "Stories over the limit wait for the next day",
                )}
                {number("xDailyReads", "Read at most", "X posts a day", "X charges for every post read")}
                {number(
                  "keepDays",
                  "Keep stories for",
                  "days",
                  "Saved stories and anything that was in a brief are kept",
                )}
              </div>
            </section>

            <section className="brief-section" id="running">
              <h3>Running</h3>
              {toggle(
                "keepInTray",
                "Keep running when the window is closed",
                "Envoy stays in the notification area so the brief is written on time.",
              )}
              {toggle("autostart", "Start with Windows", "Starts hidden, in the notification area.")}
              {toggle("notify", "Tell me when the brief is ready", "One notification a day.")}
            </section>

            <section className="brief-section" id="agents">
              <h3>Connected agents</h3>
              {toggle(
                "agentAccess",
                "Connected agents can use Envoy",
                "They can read everything here, mail and chats included, and act for you on this computer.",
              )}
            </section>

            <div className="save-bar">
              {error && <p className="error">{error}</p>}
              {done && !dirty && (
                <span className="ok">
                  <CircleCheck size={14} />
                  Saved
                </span>
              )}
              <button type="button" className="btn ghost" disabled={!dirty} onClick={() => setDraft(saved)}>
                Discard
              </button>
              <button className="btn primary" disabled={!dirty}>
                Save settings
              </button>
            </div>
          </form>

          <section className="brief-section" id="appearance">
            <h3>Appearance</h3>
            <AppearanceSettings />
          </section>

          <Models />

          <section className="brief-section" id="keys">
            <h3>Source keys</h3>
            <p className="secondary note">
              Kept in Windows Credential Manager, never in Envoy's files. A stored key is not shown again.
            </p>
            {keys &&
              KEYS.map(([name, title, text, hint]) => (
                <Key
                  key={name}
                  name={name}
                  title={title}
                  text={text}
                  hint={hint}
                  stored={keys[name]}
                  changed={() => {
                    void loadKeys();
                    void reload();
                  }}
                />
              ))}
          </section>

          <section className="brief-section">
            <h3>Mail accounts</h3>
            <div className="form-row">
              <button className="btn" onClick={onAccounts}>
                <UsersRound size={15} />
                Manage accounts
              </button>
            </div>
          </section>
        </main>
      </div>
    </div>
  );
}
