// The only file that talks to the shell. Mirrors src-tauri/src/commands.rs, digest_commands.rs,
// assist_commands.rs, whatsapp_commands.rs, theme.rs and `take_open` and `set_unsaved` in lib.rs; change them together.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { tauriBackend, type Backend } from "../theme-kit/appearance";
import type { Changed, RunStatus } from "./digest-types";
import type { Api } from "./types";

const tauri: Api = {
  clientReady: () => invoke("client_ready"),
  setClient: (text, secret) => invoke("set_client", { text, secret }),
  signIn: (hint) => invoke("sign_in", { hint }),
  cancelSignIn: () => invoke("cancel_sign_in"),
  listAccounts: () => invoke("list_accounts"),
  removeAccount: (account) => invoke("remove_account", { account }),
  mailbox: (account) => invoke("mailbox", { account }),
  listThreads: (view, cursor) => invoke("list_threads", { view, cursor }),
  getThread: (account, thread, showRemote) => invoke("get_thread", { account, thread, showRemote }),
  modifyThread: (account, thread, action) => invoke("modify_thread", { account, thread, action }),
  openLink: (url) => invoke("open_link", { url }),

  overview: () => invoke("overview"),
  listBriefs: () => invoke("list_briefs"),
  getBrief: (id) => invoke("get_brief", { id }),
  briefMarkdown: (id) => invoke("brief_markdown", { id }),
  runNow: (what) => invoke("run_now", { what }),
  runStatus: () => invoke("run_status"),
  listItems: (filter) => invoke("list_items", { filter }),
  viewFilter: (name) => invoke("view_filter", { name }),
  setView: (name, filter) => invoke("set_view", { name, filter }),
  view: (name, list) => invoke("view", { name, list }),
  sourceNoise: () => invoke("source_noise"),
  markItem: (id, mark) => invoke("mark_item", { id, mark }),
  setOpportunityStatus: (id, status) => invoke("set_opportunity_status", { id, status }),
  setImportant: (id, important) => invoke("set_important", { id, important }),
  listSources: () => invoke("list_sources"),
  starterSources: () => invoke("starter_sources"),
  saveSource: (source) => invoke("save_source", { source }),
  deleteSource: (id) => invoke("delete_source", { id }),
  trySource: (source) => invoke("try_source", { source }),
  getSettings: () => invoke("get_settings"),
  saveSettings: (patch) => invoke("save_settings", { patch }),
  keyStatus: () => invoke("key_status"),
  setKey: (name, value) => invoke("set_key", { name, value }),
  modelsUi: (cmd, args) => invoke("models_ui", { cmd, args }),
  onRun: (listener) => listen<RunStatus>("envoy://run", (event) => listener(event.payload)),
  onDataChanged: (listener) => listen<Changed[]>("envoy://data-changed", (event) => listener(event.payload)),

  assistRequests: (limit) => invoke("assist_requests", { limit }),
  assistSubmit: (text) => invoke("assist_submit", { text }),
  assistFollowUp: (id, text) => invoke("assist_follow_up", { id, text }),
  assistAnswer: (id, questionId, text) => invoke("assist_answer", { id, questionId, text }),
  assistCancel: (id) => invoke("assist_cancel", { id }),
  assistResume: (id) => invoke("assist_resume", { id }),
  historyChanges: (query) => invoke("history_changes", { query }),
  historyProfileVersions: () => invoke("history_profile_versions"),
  historyUndoChange: (id) => invoke("history_undo_change", { id }),
  historyUndoSome: (ids) => invoke("history_undo_some", { ids }),
  historyUndoRequest: (request) => invoke("history_undo_request", { request }),
  historyResolve: (conflict, keep) => invoke("history_resolve", { conflict, keep }),
  historyRestoreProfile: (change) => invoke("history_restore_profile", { change }),
  historyErase: (change, confirmed) => invoke("history_erase", { change, confirmed }),
  onRequests: (listener) => listen<number>("envoy://requests", (event) => listener(event.payload)),

  whatsappStatus: () => invoke("whatsapp_status"),
  whatsappLink: () => invoke("whatsapp_link"),
  whatsappUnlink: () => invoke("whatsapp_unlink"),
  whatsappMessages: (chat) => invoke("whatsapp_messages", { chat }),
  whatsappSend: (chat, text) => invoke("whatsapp_send", { chat, text }),
  onWhatsApp: (listener) => listen("envoy://whatsapp", () => listener()),

  takeOpen: () => invoke("take_open"),
  onOpen: (listener) => listen("envoy://open", () => listener()),
  setUnsaved: (on) => invoke("set_unsaved", { on }),
};

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// Outside the shell (the dev server opened in a browser) the page runs on sample data, so the
// interface can be worked on and checked without Google or a model. The sample is left out of
// release builds.
const backend: Promise<Api> =
  inTauri || !import.meta.env.DEV
    ? Promise.resolve(tauri)
    : Promise.all([import("./sample"), import("./sample-digest"), import("./sample-assist")]).then(
        ([mail, digest, assist]) => ({
          ...mail.sampleApi(),
          ...digest.sampleDigest(),
          ...assist.sampleAssist(),
          // Only another program asks the window to show something.
          takeOpen: async () => null,
          onOpen: async () => () => {},
          setUnsaved: async () => {},
        }),
      );

export const api = new Proxy({} as Api, {
  get:
    (_, name: keyof Api) =>
    (...args: unknown[]) =>
      backend.then((b) => (b[name] as (...a: unknown[]) => unknown)(...args)),
});

/** The operations on the appearance, for core/appearance.ts. */
const sampleTheme = inTauri || !import.meta.env.DEV ? null : import("./sample-theme");
export const themeBackend: Backend = sampleTheme
  ? { call: (op, args) => sampleTheme.then((sample) => sample.call(op, args)) }
  : tauriBackend(invoke, listen);
