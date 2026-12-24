// The page last shown, kept so that a window made anew opens where the one before it was closed.
import { useAssist } from "./assist";
import { useDigest, VIEW_NAMES, type ViewName } from "./digest";

const KEY = "envoy.page";
const ASSISTANT = "assistant";

export function keepPage(page: ViewName | typeof ASSISTANT) {
  localStorage.setItem(KEY, page);
}

export function restorePage() {
  const page = localStorage.getItem(KEY);
  if (page === ASSISTANT) useAssist.getState().show();
  const view = VIEW_NAMES.find((name) => name === page);
  if (view) useDigest.getState().show(view);
}
