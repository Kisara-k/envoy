import type { Account } from "../core/types";

// One colour per account, in the order the accounts were added.
const TONES = ["#5fd3a8", "#6cb6ff", "#f0b35b", "#f08fb0", "#b79cff", "#7fd7e6", "#d6c36a", "#f29a76"];

export function toneOf(accounts: Account[], id: string): string {
  const index = accounts.findIndex((a) => a.id === id);
  return TONES[(index < 0 ? 0 : index) % TONES.length];
}

/** The part of the address before the @, which is how accounts are told apart in a list. */
export function shortName(email: string): string {
  return email.split("@")[0];
}
