import { useEffect, useState } from "react";
import { CircleCheck, UsersRound } from "lucide-react";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import type { Engine, KeyName, KeyStatus, Settings as SettingsData } from "../../core/digest-types";
import { useMail } from "../../core/store";
import { messageOf } from "../../core/types";

const ENGINES: [Engine, string, string][] = [
  [
    "claude",
    "Claude plan",
    "Runs Claude Code on this computer, signed in with your Claude subscription. No key, nothing billed per request; it counts against your plan's limits. Install Claude Code and sign in once by running claude in a terminal.",
  ],
  [
    "compatible",
    "OpenRouter or Ollama",
    "Any OpenAI-compatible endpoint. OpenRouter: https://openrouter.ai/api/v1 with a key. Ollama on this computer: http://localhost:11434/v1 with no key, and nothing leaves the machine.",
  ],
  ["anthropic", "Anthropic API key", "Anthropic's API, billed per request to the key stored below."],
];

const KEYS: [KeyName, string, string, string][] = [
  ["anthropic", "Anthropic API key", "Only for the Anthropic API engine.", "sk-ant-..."],
  [
    "model",
    "Endpoint key",
    "Only for the OpenRouter or Ollama engine. A local Ollama needs none.",
    "sk-or-...",
  ],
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
        <span className="muted">{text}</span>
      </div>
      {stored ? (
        <div className="form-row">
          <span className="ok">
            <CircleCheck size={14} />
            Stored
          </span>
          <button className="btn quiet danger" disabled={busy} onClick={() => void store("")}>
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
          <span className="field">
            <input
              type="password"
              autoComplete="off"
              spellCheck={false}
              aria-label={title}
              placeholder={hint}
              value={value}
              onChange={(e) => setValue(e.target.value)}
            />
          </span>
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

export function Settings({ onAccounts }: { onAccounts: () => void }) {
  const reload = useDigest((s) => s.reload);
  const version = useDigest((s) => s.settingsVersion);
  const [form, setForm] = useState<{ saved: SettingsData; draft: SettingsData } | null>(null);
  const [keys, setKeys] = useState<KeyStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);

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

  if (!form) return <div className="page" aria-busy="true" />;
  const { saved, draft } = form;
  const setDraft = (next: SettingsData) => setForm({ saved, draft: next });
  const set = <K extends keyof SettingsData>(key: K, value: SettingsData[K]) => {
    setDraft({ ...draft, [key]: value });
    setDone(false);
  };
  // Model names belong to an engine: switching offers that engine's usual ones.
  const choose = (engine: Engine) => {
    if (engine === draft.engine) return;
    const claude = engine !== "compatible";
    setDraft({
      ...draft,
      engine,
      judgeModel: claude ? "claude-haiku-5-5" : "",
      briefModel: claude ? "claude-opus-5-5" : "",
    });
    setDone(false);
  };
  const patch = edited(saved, draft);
  const dirty = Object.keys(patch).length > 0;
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
    <label className="field num" data-tip={tip}>
      {label}
      <span className="with-unit">
        <input type="number" min={0} value={draft[key]} onChange={(e) => set(key, Number(e.target.value))} />
        {unit}
      </span>
    </label>
  );
  const toggle = (key: "keepInTray" | "autostart" | "notify" | "readOnly", label: string, text: string) => (
    <div className="toggle">
      <button
        className="switch"
        role="switch"
        aria-checked={draft[key]}
        aria-label={label}
        onClick={() => set(key, !draft[key])}
        type="button"
      />
      <div>
        <b>{label}</b>
        <span className="muted">{text}</span>
      </div>
    </div>
  );

  return (
    <div className="page">
      <div className="page-grid narrow">
        <main className="pane glass brief">
          <header className="page-head">
            <div>
              <h2>Settings</h2>
            </div>
          </header>

          <form className="settings" onSubmit={(e) => void save(e)}>
            <section className="brief-section">
              <h3>Safety</h3>
              {toggle(
                "readOnly",
                "Read-only mode",
                "Envoy only reads. It does not mark mail as read, star, archive or delete it, and it does not send WhatsApp messages.",
              )}
            </section>

            <section className="brief-section">
              <h3>What you care about</h3>
              <p className="muted note">
                Written in your own words: what you work on, what you want to hear about, what you do not.
                Envoy gives this to Claude with every story it judges, so it decides what reaches you.
              </p>
              <label className="field profile">
                <span className="sr-only">Your interests</span>
                <textarea
                  value={draft.profile}
                  rows={7}
                  placeholder={
                    "For example:\nI am a final-year student building AI agents that run on my own machine.\nI care about: local models, agent tooling, developer tools.\nI do not care about: funding news, crypto."
                  }
                  onChange={(e) => set("profile", e.target.value)}
                />
              </label>
            </section>

            <section className="brief-section">
              <h3>Schedule and limits</h3>
              <div className="field-row">
                <label className="field num">
                  Brief written at
                  <input
                    type="time"
                    value={draft.briefTime}
                    onChange={(e) => set("briefTime", e.target.value)}
                  />
                </label>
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
                  "Caps what a day can cost. Stories over the limit wait for the next day",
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

            <section className="brief-section">
              <h3>Model</h3>
              <div className="tabs" role="radiogroup" aria-label="Model engine">
                {ENGINES.map(([engine, label]) => (
                  <button
                    key={engine}
                    type="button"
                    role="radio"
                    aria-checked={draft.engine === engine}
                    onClick={() => choose(engine)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <p className="muted note">{ENGINES.find(([engine]) => engine === draft.engine)?.[2]}</p>
              <div className="field-row">
                {draft.engine === "compatible" && (
                  <label className="field model">
                    Endpoint address
                    <input
                      value={draft.endpoint}
                      spellCheck={false}
                      placeholder="http://localhost:11434/v1"
                      onChange={(e) => set("endpoint", e.target.value)}
                    />
                  </label>
                )}
                <label className="field model">
                  Judging
                  <input
                    value={draft.judgeModel}
                    spellCheck={false}
                    onChange={(e) => set("judgeModel", e.target.value)}
                  />
                </label>
                <label className="field model">
                  Writing the brief
                  <input
                    value={draft.briefModel}
                    spellCheck={false}
                    onChange={(e) => set("briefModel", e.target.value)}
                  />
                </label>
              </div>
              <p className="muted note">
                Judging runs on every story, so a small model keeps it cheap and quick. The brief is one
                request a day.
              </p>
            </section>

            <section className="brief-section">
              <h3>Running</h3>
              {toggle(
                "keepInTray",
                "Keep running when the window is closed",
                "Envoy stays in the notification area so the brief is written on time.",
              )}
              {toggle("autostart", "Start with Windows", "Starts hidden, in the notification area.")}
              {toggle("notify", "Tell me when the brief is ready", "One notification a day.")}
            </section>

            <div className="save-bar">
              {error && <p className="error">{error}</p>}
              {done && !dirty && (
                <span className="ok">
                  <CircleCheck size={14} />
                  Saved
                </span>
              )}
              <button type="button" className="btn quiet" disabled={!dirty} onClick={() => setDraft(saved)}>
                Discard
              </button>
              <button className="btn primary" disabled={!dirty}>
                Save settings
              </button>
            </div>
          </form>

          <section className="brief-section">
            <h3>Keys</h3>
            <p className="muted note">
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
