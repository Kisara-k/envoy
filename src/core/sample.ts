// Sample data for working on the interface in a browser, without the shell or Google.
// Loaded only by the dev server (see api.ts). Add `?empty` to the address for the first-run state
// and `?trouble` for an account that needs sign-in plus a failing action.
import type {
  Account,
  Action,
  MailApi,
  Mailbox,
  Message,
  ThreadDetail,
  ThreadPage,
  ThreadSummary,
  View,
} from "./types";

const PAGE = 25;
const HOUR = 3_600_000;
const wait = (ms = 140) => new Promise((r) => setTimeout(r, ms));

interface Stored {
  summary: ThreadSummary;
  messages: Message[];
}

const people = [
  ["Mira Okafor", "mira@northwind.example"],
  ["Jonas Lindqvist", "jonas@fjord.example"],
  ["GitHub", "notifications@github.example"],
  ["Priya Raman", "priya@studio.example"],
  ["Hartley & Sons Building Supplies Ltd", "accounts@hartley.example"],
  ["Tomás Herrera", "tomas@herrera.example"],
  ["Rail Tickets", "no-reply@rail.example"],
  ["Lena", "lena@family.example"],
];

const subjects = [
  "Quarterly planning notes and the open questions we still need to settle before Friday",
  "Re: Dinner on Saturday?",
  "[envoy] Pull request #42: cache summaries by history id",
  "Draft of the brochure, second pass",
  "Invoice 2026-1187 for October deliveries",
  "Photos from the lake",
  "Your booking is confirmed",
  "Can you call me when you have a minute",
  "Minutes of the residents' meeting",
  "Welcome to the beta",
];

const newsletter = `
<table width="100%" cellpadding="0" cellspacing="0" style="background:#f3f5f4"><tr><td align="center">
<table width="560" cellpadding="0" cellspacing="0" style="background:#ffffff;border-radius:8px">
<tr><td style="padding:28px 32px 8px"><img src="https://placehold.co/120x32/png" alt="Rail Tickets" width="120" height="32"></td></tr>
<tr><td style="padding:8px 32px 28px;font-family:Arial,sans-serif;color:#1b1f1d">
<h2 style="margin:0 0 12px">Your booking is confirmed</h2>
<p>Thank you for travelling with us. Your seats are reserved on the <b>07:42 from Zürich HB to Milano Centrale</b>.</p>
<p><a href="https://rail.example/bookings/AB12CD" style="color:#0b6b4f">View or change the booking</a></p>
<p style="color:#6a726e;font-size:12px">You are receiving this because you bought a ticket.</p>
</td></tr></table></td></tr></table>`;

function build(accounts: Account[]): Stored[] {
  const now = Date.now();
  const out: Stored[] = [];
  let n = 0;
  accounts.forEach((account, a) => {
    const count = [34, 22, 9][a] ?? 6;
    for (let i = 0; i < count; i++, n++) {
      const [name, email] = people[(i + a * 3) % people.length];
      const subject = subjects[(i * 3 + a) % subjects.length];
      const date = now - (i * (a + 1) * 2.3 + a * 0.7 + 0.2) * HOUR;
      const replies = i % 5 === 1 ? 3 : 1;
      const unread = i % 4 === 0;
      const labels = ["INBOX", ...(unread ? ["UNREAD"] : []), ...(i % 9 === 2 ? ["STARRED"] : [])];
      const html = subject.startsWith("Your booking");
      const messages: Message[] = Array.from({ length: replies }, (_, m) => {
        const mine = m % 2 === 1;
        return {
          id: `m${n}-${m}`,
          from: mine ? { name: "", email: account.email } : { name, email },
          to: [mine ? { name, email } : { name: "", email: account.email }],
          cc: m === 0 && i % 6 === 0 ? [{ name: "Planning group", email: "planning@northwind.example" }] : [],
          dateMs: date - (replies - 1 - m) * HOUR * 5,
          snippet: mine
            ? "Sounds good, see you then."
            : "Thanks for getting back to me so quickly. I had a look and",
          bodyHtml: html ? newsletter : null,
          bodyText: html
            ? null
            : mine
              ? "Sounds good, see you then.\n\nSent from Envoy"
              : `Hi,\n\nThanks for getting back to me so quickly. I had a look and it all seems fine, with one small thing: the figures on page 3 do not add up to the total in the summary.\n\nThe working copy is at https://docs.example/d/1a2b3c if you want to check it.\n\nBest,\n${name}`,
          remoteBlocked: html,
          attachments:
            subject.startsWith("Invoice") && m === 0
              ? [
                  { filename: "invoice-2026-1187.pdf", mimeType: "application/pdf", size: 48_213 },
                  {
                    filename: "delivery-notes-october-all-sites.xlsx",
                    mimeType: "application/vnd.ms-excel",
                    size: 1_204_000,
                  },
                ]
              : [],
          unread: unread && m === replies - 1,
          labels,
        };
      });
      out.push({
        summary: {
          accountId: account.id,
          id: `t${n}`,
          historyId: "1",
          subject,
          senders: replies > 1 ? [name, account.email.split("@")[0]] : [name],
          snippet: messages[messages.length - 1].snippet,
          dateMs: date,
          messageCount: replies,
          unread,
          starred: labels.includes("STARRED"),
          labels,
        },
        messages,
      });
    }
  });
  return out;
}

export function sampleApi(): MailApi {
  const params = new URLSearchParams(window.location.search);
  const empty = params.has("empty");
  const trouble = params.has("trouble");
  let clientReady = !empty;
  let accounts: Account[] = empty
    ? []
    : [
        { id: "kd.personal@gmail.com", email: "kd.personal@gmail.com", needsSignIn: false },
        { id: "studio.work@gmail.com", email: "studio.work@gmail.com", needsSignIn: false },
        {
          id: "a.very.long.address.for.newsletters@gmail.com",
          email: "a.very.long.address.for.newsletters@gmail.com",
          needsSignIn: trouble,
        },
      ];
  let store = build(accounts);
  let waiting: ((reason: unknown) => void) | null = null;

  const binned = new Map<ThreadSummary, string[]>();
  const matches = (s: ThreadSummary, view: View) =>
    (!view.account || s.accountId === view.account) &&
    (view.label ? s.labels.includes(view.label) : !s.labels.includes("TRASH")) &&
    (!view.query || `${s.subject} ${s.senders.join(" ")}`.toLowerCase().includes(view.query.toLowerCase()));

  return {
    async clientReady() {
      return clientReady;
    },
    async setClient(text) {
      await wait();
      if (!text.trim().startsWith("{") && !text.trim().endsWith(".apps.googleusercontent.com"))
        throw { kind: "other", message: "A client ID ends with .apps.googleusercontent.com" };
      clientReady = true;
    },
    signIn(hint) {
      return new Promise<Account>((resolve, reject) => {
        waiting = reject;
        setTimeout(() => {
          if (waiting !== reject) return;
          waiting = null;
          const email = hint ?? `new.account.${accounts.length + 1}@gmail.com`;
          const account = { id: email, email, needsSignIn: false };
          accounts = [...accounts.filter((a) => a.id !== email), account];
          if (!hint) store = [...store, ...build([account])];
          resolve(account);
        }, 1800);
      });
    },
    async cancelSignIn() {
      waiting?.({ kind: "cancelled", message: "Sign-in was cancelled" });
      waiting = null;
    },
    async listAccounts() {
      return accounts;
    },
    async removeAccount(id) {
      await wait();
      accounts = accounts.filter((a) => a.id !== id);
      store = store.filter((s) => s.summary.accountId !== id);
    },
    async mailbox(account): Promise<Mailbox> {
      await wait();
      return {
        accountId: account,
        inboxUnread: store.filter(
          (s) => s.summary.accountId === account && s.summary.unread && s.summary.labels.includes("INBOX"),
        ).length,
        labels: [
          { id: "INBOX", name: "INBOX", system: true },
          { id: "Label_1", name: "Receipts", system: false },
          { id: "Label_2", name: "Travel and bookings", system: false },
        ],
      };
    },
    async listThreads(view, cursor): Promise<ThreadPage> {
      await wait(260);
      const failing = accounts.filter((a) => a.needsSignIn && (!view.account || view.account === a.id));
      const rows = store
        .map((s) => s.summary)
        .filter((s) => matches(s, view) && !failing.some((a) => a.id === s.accountId))
        .sort((a, b) => b.dateMs - a.dateMs);
      const from = cursor ? Number(cursor) : 0;
      return {
        threads: rows.slice(from, from + PAGE),
        cursor: from + PAGE < rows.length ? String(from + PAGE) : null,
        stale: false,
        errors: failing.map((a) => ({
          accountId: a.id,
          kind: "needs_sign_in",
          message: `${a.email} needs to sign in again`,
        })),
      };
    },
    async getThread(account, thread, showRemote): Promise<ThreadDetail> {
      await wait(200);
      const found = store.find((s) => s.summary.accountId === account && s.summary.id === thread);
      if (!found) throw { kind: "not_found", message: "That conversation or account no longer exists" };
      return {
        accountId: account,
        id: thread,
        historyId: found.summary.historyId,
        subject: found.summary.subject,
        messages: found.messages.map((m) => ({
          ...m,
          bodyHtml: m.bodyHtml && !showRemote ? m.bodyHtml.replace(/ src="[^"]*"/g, "") : m.bodyHtml,
          remoteBlocked: Boolean(m.bodyHtml) && !showRemote,
        })),
      };
    },
    async modifyThread(account, thread, action: Action) {
      await wait();
      if (trouble && action === "archive")
        throw { kind: "offline", message: "Could not reach Google (no connection)" };
      const found = store.find((s) => s.summary.accountId === account && s.summary.id === thread);
      if (!found) return;
      const s = found.summary;
      const set = (label: string, on: boolean) => {
        s.labels = on ? [...new Set([...s.labels, label])] : s.labels.filter((l) => l !== label);
      };
      if (action === "mark_read") set("UNREAD", false);
      if (action === "mark_unread") set("UNREAD", true);
      if (action === "star") set("STARRED", true);
      if (action === "unstar") set("STARRED", false);
      if (action === "archive") set("INBOX", false);
      if (action === "move_to_inbox" || action === "restore") {
        set("INBOX", true);
        set("SPAM", false);
        set("TRASH", false);
      }
      if (action === "trash") {
        binned.set(s, s.labels);
        set("INBOX", false);
        set("SPAM", false);
        set("TRASH", true);
      }
      if (action === "undo_trash") s.labels = binned.get(s) ?? s.labels;
      s.unread = s.labels.includes("UNREAD");
      s.starred = s.labels.includes("STARRED");
    },
    async openLink(url) {
      console.info("open link", url);
    },
  };
}
