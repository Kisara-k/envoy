// Undo for a notification, through the record of changes that the Assistant page shows.
import { toast, type Undo } from "../theme-kit/ui/toast";
import { api } from "./api";
import { messageOf } from "./types";

/** An undo that says why when it fails: the shell rejects with an `AppError`, a notification expects an Error. */
export const undoWith =
  (run: () => Promise<unknown>): Undo =>
  async () => {
    try {
      await run();
    } catch (error) {
      throw new Error(messageOf(error), { cause: error });
    }
  };

/** Takes back the change just made to a target; null when the record has none that can be undone. */
export async function undoOf(kind: string, id: number): Promise<Undo | null> {
  const target = { kind, id: String(id) };
  // The change itself went through, so a record that cannot be read only costs the button.
  const [change] = await api.historyChanges({ target, limit: 1 }).catch(() => []);
  if (!change?.undoable) return null;
  return undoWith(async () => {
    const { undone, failed, notes } = await api.historyUndoChange(change.id);
    if (undone.length === 0)
      throw new Error(
        failed[0]?.message ?? "This was changed again since. Undo it on the Assistant page, under Changes.",
      );
    if (notes.length > 0) toast(notes.join("\n"), "info");
  });
}
