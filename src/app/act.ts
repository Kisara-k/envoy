// What the owner does with a conversation, from the list, the reader or the keyboard.
import { useMail } from "../core/store";
import type { Action, ThreadSummary } from "../core/types";
import { toast } from "../theme-kit/ui/toast";

/**
 * Runs an action. Archiving takes the conversation out of sight, so its notification has Undo. Moving
 * to the bin has none: Envoy cannot yet take a conversation out of Gmail's bin to where it was.
 */
export async function act(thread: ThreadSummary, action: Action) {
  if (!(await useMail.getState().act(thread, action)) || action !== "archive") return;
  toast("Archived", "success", {
    undo: async () => {
      const mail = useMail.getState();
      if (await mail.act(thread, "move_to_inbox")) await mail.refresh();
    },
  });
}
