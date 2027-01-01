// What the owner does with a conversation, from the list, the reader or the keyboard.
import { useMail } from "../core/store";
import type { Action, ThreadSummary } from "../core/types";
import { toast } from "../theme-kit/ui/toast";

/** What takes a conversation out of sight: what the notification says, and what takes it back. */
const GONE: Partial<Record<Action, [string, Action]>> = {
  archive: ["Archived", "move_to_inbox"],
  trash: ["Moved to bin", "undo_trash"],
};

export async function act(thread: ThreadSummary, action: Action) {
  const gone = GONE[action];
  if (!(await useMail.getState().act(thread, action)) || !gone) return;
  const [text, back] = gone;
  toast(text, "success", {
    undo: async () => {
      const mail = useMail.getState();
      if (await mail.act(thread, back)) await mail.refresh();
    },
  });
}
