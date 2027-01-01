import { Undo2 } from "lucide-react";
import type { ComponentProps } from "react";
import { UndoButton } from "../../theme-kit/ui/UndoButton";

/** The kit's Undo, with the same look for several changes at once, which the kit has no wording for. */
export function Undo({ label = "Undo", ...rest }: ComponentProps<typeof UndoButton> & { label?: string }) {
  if (label === "Undo") return <UndoButton {...rest} />;
  return (
    <button type="button" className="btn small" {...rest}>
      <Undo2 aria-hidden="true" />
      {label}
    </button>
  );
}
