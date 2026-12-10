// The only file that talks to the shell. Mirrors src-tauri/src/commands.rs; change both together.
import { invoke } from "@tauri-apps/api/core";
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
};

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// Outside the shell (the dev server opened in a browser) the page runs on sample data, so the
// interface can be worked on and checked without Google. The sample is left out of release builds.
const backend: Promise<Api> =
  inTauri || !import.meta.env.DEV ? Promise.resolve(tauri) : import("./sample").then((m) => m.sampleApi());

export const api: Api = {
  clientReady: () => backend.then((b) => b.clientReady()),
  setClient: (...a) => backend.then((b) => b.setClient(...a)),
  signIn: (...a) => backend.then((b) => b.signIn(...a)),
  cancelSignIn: () => backend.then((b) => b.cancelSignIn()),
  listAccounts: () => backend.then((b) => b.listAccounts()),
  removeAccount: (...a) => backend.then((b) => b.removeAccount(...a)),
  mailbox: (...a) => backend.then((b) => b.mailbox(...a)),
  listThreads: (...a) => backend.then((b) => b.listThreads(...a)),
  getThread: (...a) => backend.then((b) => b.getThread(...a)),
  modifyThread: (...a) => backend.then((b) => b.modifyThread(...a)),
  openLink: (...a) => backend.then((b) => b.openLink(...a)),
};
