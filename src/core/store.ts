import { create } from "zustand";
import { api } from "./api";
import { appendPage, applyAction, keyOf, leavesView, unreadChange } from "./listing";
import { messageOf } from "./types";
import type {
  Account,
  AccountError,
  Action,
  AppError,
  Mailbox,
  ThreadDetail,
  ThreadSummary,
  View,
} from "./types";

export const INBOX: View = { account: null, label: "INBOX", query: null };

interface State {
  ready: boolean;
  clientReady: boolean;
  accounts: Account[];
  mailboxes: Record<string, Mailbox>;

  view: View;
  threads: ThreadSummary[];
  cursor: string | null;
  list: "loading" | "ready";
  loadingMore: boolean;
  refreshing: boolean;
  /** True when the list is the last known one, not a fresh one. */
  stale: boolean;
  errors: AccountError[];

  /** Key of the open conversation. */
  openKey: string | null;
  detail: ThreadDetail | null;
  detailError: string | null;
  showRemote: boolean;

  signingIn: boolean;
  /** Read-only mode: nothing in Gmail is changed. True until the saved setting says otherwise. */
  readOnly: boolean;
  /** A short message about something that did not work, shown until dismissed. */
  notice: string | null;

  init(): Promise<void>;
  setView(view: View): Promise<void>;
  refresh(): Promise<void>;
  loadMore(): Promise<void>;
  open(thread: ThreadSummary): Promise<void>;
  close(): void;
  showImages(): Promise<void>;
  /** False when it did not go through; the notice says why. */
  act(thread: ThreadSummary, action: Action): Promise<boolean>;
  saveClient(text: string, secret: string | null): Promise<void>;
  connect(hint: string | null): Promise<void>;
  cancelConnect(): Promise<void>;
  removeAccount(id: string): Promise<void>;
  dismissNotice(): void;
}

// Answers to an older list request are dropped when a newer one has started.
let listRequest = 0;

export const useMail = create<State>((set, get) => {
  async function loadMailboxes() {
    const { accounts } = get();
    const results = await Promise.allSettled(
      accounts.filter((a) => !a.needsSignIn).map((a) => api.mailbox(a.id)),
    );
    const mailboxes = { ...get().mailboxes };
    for (const r of results) if (r.status === "fulfilled") mailboxes[r.value.accountId] = r.value;
    set({ mailboxes });
  }

  async function loadList(quiet: boolean) {
    const request = ++listRequest;
    const { view } = get();
    set(
      quiet ? { refreshing: true } : { list: "loading", threads: [], cursor: null, errors: [], stale: false },
    );
    try {
      const page = await api.listThreads(view, null);
      if (request !== listRequest) return;
      set({
        threads: page.threads,
        cursor: page.cursor,
        stale: page.stale,
        errors: page.errors,
        list: "ready",
      });
      // An account whose sign-in ran out is flagged by the backend while listing.
      if (page.errors.some((e) => e.kind === "needs_sign_in")) set({ accounts: await api.listAccounts() });
    } catch (e) {
      if (request !== listRequest) return;
      set({ list: "ready", notice: messageOf(e) });
    } finally {
      if (request === listRequest) set({ refreshing: false });
    }
  }

  return {
    ready: false,
    clientReady: false,
    accounts: [],
    mailboxes: {},
    view: INBOX,
    threads: [],
    cursor: null,
    list: "loading",
    loadingMore: false,
    refreshing: false,
    stale: false,
    errors: [],
    openKey: null,
    detail: null,
    detailError: null,
    showRemote: false,
    signingIn: false,
    readOnly: true,
    notice: null,

    async init() {
      try {
        const [clientReady, accounts, readOnly] = await Promise.all([
          api.clientReady(),
          api.listAccounts(),
          api.getSettings().then(
            (s) => s.readOnly,
            () => true,
          ),
        ]);
        set({ clientReady, accounts, readOnly, ready: true });
        if (accounts.length > 0) await Promise.all([loadList(false), loadMailboxes()]);
        else set({ list: "ready" });
      } catch (e) {
        set({ ready: true, list: "ready", notice: messageOf(e) });
      }
    },

    async setView(view) {
      set({ view, openKey: null, detail: null, detailError: null });
      await loadList(false);
    },

    async refresh() {
      if (get().accounts.length === 0) return;
      await Promise.all([loadList(true), loadMailboxes()]);
    },

    async loadMore() {
      const { cursor, view, loadingMore } = get();
      if (!cursor || loadingMore) return;
      const request = listRequest;
      set({ loadingMore: true });
      try {
        const page = await api.listThreads(view, cursor);
        if (request !== listRequest) return;
        set({ threads: appendPage(get().threads, page.threads), cursor: page.cursor });
        if (page.errors.length > 0) set({ errors: page.errors });
      } catch (e) {
        set({ notice: messageOf(e) });
      } finally {
        set({ loadingMore: false });
      }
    },

    async open(thread) {
      const key = keyOf(thread);
      set({ openKey: key, detail: null, detailError: null, showRemote: false });
      try {
        const detail = await api.getThread(thread.accountId, thread.id, false);
        if (get().openKey !== key) return;
        set({ detail });
        // Opening marks it read in Gmail, unless read-only mode is on.
        if (thread.unread && !get().readOnly) void get().act(thread, "mark_read");
      } catch (e) {
        if (get().openKey === key) set({ detailError: messageOf(e) });
      }
    },

    close() {
      set({ openKey: null, detail: null, detailError: null });
    },

    async showImages() {
      const { detail, openKey } = get();
      if (!detail) return;
      try {
        const shown = await api.getThread(detail.accountId, detail.id, true);
        if (get().openKey === openKey) set({ detail: shown, showRemote: true });
      } catch (e) {
        set({ notice: messageOf(e) });
      }
    },

    async act(thread, action) {
      if (get().readOnly) {
        set({ notice: "Read-only mode is on, so Envoy does not change your mail. Turn it off in Settings" });
        return false;
      }
      const key = keyOf(thread);
      const before = {
        threads: get().threads,
        mailboxes: get().mailboxes,
        openKey: get().openKey,
        detail: get().detail,
      };
      const box = before.mailboxes[thread.accountId];
      const change = unreadChange(thread, action);
      const leaves = leavesView(get().view, action);
      set({
        threads: applyAction(before.threads, get().view, key, action),
        mailboxes: box
          ? {
              ...before.mailboxes,
              [thread.accountId]: { ...box, inboxUnread: Math.max(0, box.inboxUnread + change) },
            }
          : before.mailboxes,
        ...(leaves && before.openKey === key ? { openKey: null, detail: null } : {}),
      });
      try {
        await api.modifyThread(thread.accountId, thread.id, action);
        return true;
      } catch (e) {
        // Put things back as they were and say why.
        set({ ...before, notice: messageOf(e) });
        return false;
      }
    },

    async saveClient(text, secret) {
      await api.setClient(text, secret);
      set({ clientReady: true });
    },

    async connect(hint) {
      set({ signingIn: true });
      try {
        await api.signIn(hint);
        set({ accounts: await api.listAccounts() });
        await Promise.all([loadList(get().threads.length > 0), loadMailboxes()]);
      } catch (e) {
        if ((e as AppError).kind !== "cancelled") throw e;
      } finally {
        set({ signingIn: false });
      }
    },

    async cancelConnect() {
      await api.cancelSignIn();
    },

    async removeAccount(id) {
      await api.removeAccount(id);
      const accounts = await api.listAccounts();
      const view = get().view.account === id ? INBOX : get().view;
      set({ accounts, view, openKey: null, detail: null });
      if (accounts.length > 0) await loadList(false);
      else set({ threads: [], cursor: null, errors: [], stale: false, list: "ready" });
    },

    dismissNotice() {
      set({ notice: null });
    },
  };
});
