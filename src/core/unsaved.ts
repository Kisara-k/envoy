// Tells the shell while something typed is not sent or saved yet, or a sign-in is waiting. Closing
// to the notification area then only hides the window; otherwise it is destroyed, and the page with it.
import { useEffect } from "react";
import { api } from "./api";

const held = new Set<symbol>();
let told: boolean | null = null;
let telling = Promise.resolve();

// One message after the other, each with the state of that moment, so that the last one is right.
function tell() {
  telling = telling
    .then(async () => {
      const now = held.size > 0;
      if (now === told) return;
      await api.setUnsaved(now);
      told = now;
    })
    .catch(() => {});
  return telling;
}

/** Holds the page until the returned function is called. */
export function hold() {
  const mine = Symbol();
  held.add(mine);
  void tell();
  return () => {
    held.delete(mine);
    void tell();
  };
}

export function useUnsaved(unsaved: boolean) {
  useEffect(() => {
    if (unsaved) return hold();
    // Also at the start, since a page loaded again has lost what the one before it held.
    void tell();
  }, [unsaved]);
}
