// Everything about models outside a run: the shared Models page, naming what a task runs on, and
// showing what a brief used.
import { useCallback, useEffect, useRef, useState } from "react";
import { ModelsPage, type Call } from "../../agent-kit/models";
import type { ModelsData } from "../../agent-kit/models/types";
import { api } from "../../core/api";
import { say, useDigest } from "../../core/digest";
import type { Usage } from "../../core/digest-types";
import { useUnsaved } from "../../core/unsaved";

/** Set when something asks for the Models section before Settings is on screen. */
let wanted = false;

/** Shows Settings at its Models section. */
export function openModels() {
  wanted = true;
  if (useDigest.getState().view === "settings") reveal();
  else useDigest.getState().show("settings");
}

function reveal() {
  const section = document.getElementById("models");
  if (!wanted || !section) return;
  wanted = false;
  section.scrollIntoView({ block: "start" });
}

const CHANGES = ["set_key", "set_provider", "save_preset", "delete_preset", "set_task", "undo"];

export function Models() {
  const reload = useDigest((s) => s.reload);
  // The shared page keeps its forms to itself: anything typed or chosen counts until a change is stored.
  const [typed, setTyped] = useState(false);
  useUnsaved(typed);
  const edited = useCallback(() => setTyped(true), []);
  const call = useCallback<Call>(
    async (cmd, args) => {
      const result = await api.modelsUi(cmd, args);
      // Once the page has its height, a link to it can be followed.
      if (cmd === "get") requestAnimationFrame(reveal);
      // What the rest of the window says about models follows the change.
      if (CHANGES.includes(cmd)) {
        setTyped(false);
        void reload();
      }
      return result;
    },
    [reload],
  );
  return (
    <section className="brief-section models" id="models">
      <h3>Models</h3>
      <p className="secondary note">
        Which model each of Envoy's tasks runs on. Presets and provider keys are shared with your other
        applications.
      </p>
      <ModelsPage call={call} app="envoy" onEdit={edited} />
    </section>
  );
}

/** Names the preset that judges stories, or says that no model is chosen for it. */
export function ModelNote() {
  const overview = useDigest((s) => s.overview);
  const [data, setData] = useState<ModelsData | null>(null);
  const asked = useRef(0);
  // A new overview follows every change made on the Models page.
  useEffect(() => {
    const mine = ++asked.current;
    api.modelsUi("get", {}).then((next: ModelsData) => {
      if (mine === asked.current) setData(next);
    }, say);
  }, [overview]);

  const task = data?.tasks["envoy.judge"];
  if (!data || !task) return null;
  const preset = data.presets.find((p) => p.id === task.preset)?.name ?? task.preset;
  const problem = task.resolved?.problem?.message;
  return (
    <p className="secondary note">
      {problem ?? `Stories are judged by your ${preset} preset.`}{" "}
      <button type="button" className="link" onClick={openModels}>
        {problem ? "Choose one in Models" : "Change in Models"}
      </button>
    </p>
  );
}

const STEPS: Record<string, string> = {
  "envoy.judge": "Judging stories",
  "envoy.judge_mail": "Judging messages",
  "envoy.brief": "Writing the brief",
};
const PROVIDERS: Record<string, string> = { claude: "Claude", openrouter: "OpenRouter", ollama: "Ollama" };
const tokens = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** The tokens each step of a brief used and what it ran on. */
export function BriefUsage({ usage }: { usage: Usage }) {
  const steps = usage.steps ?? [];
  if (steps.length === 0) return null;
  return (
    <section className="pane card flush side-card">
      <h3>This brief used</h3>
      <ul className="usage">
        {steps.map((s) => (
          <li key={`${s.task} ${s.provider} ${s.model}`}>
            <span>{STEPS[s.task] ?? s.task}</span>
            <span className="usage-tokens">{tokens.format(s.inputTokens + s.outputTokens)} tokens</span>
            <span className="secondary usage-on">
              {PROVIDERS[s.provider] ?? s.provider}, {s.model}
            </span>
          </li>
        ))}
      </ul>
      {usage.xPosts > 0 && <p className="secondary">{usage.xPosts} X posts read</p>}
    </section>
  );
}
