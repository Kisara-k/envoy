import type { Account } from "../core/types";

// One colour per account, in the order the accounts were added (--app-tone-1 to 8 in tokens.css).
const TONES = 8;

export function toneOf(accounts: Account[], id: string): string {
  const index = accounts.findIndex((a) => a.id === id);
  return `var(--app-tone-${(Math.max(index, 0) % TONES) + 1})`;
}

/** The part of the address before the @, which is how accounts are told apart in a list. */
export function shortName(email: string): string {
  return email.split("@")[0];
}
