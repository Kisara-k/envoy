// A dialog that is open for as long as it is on screen. Escape and the buttons close it through the
// element, so that focus returns to whatever opened it.
import { useEffect, useId, useRef, type ReactNode } from "react";
import { liftTips } from "../../design/dialog-tips";

export function Modal({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: (close: () => void) => ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (!ref.current?.open) ref.current?.showModal();
  }, []);
  useEffect(liftTips, []);
  return (
    <dialog ref={ref} className="dialog assist-dialog" aria-labelledby={id} onClose={onClose}>
      <div className="dialog-head">
        <h2 id={id}>{title}</h2>
      </div>
      {children(() => ref.current?.close())}
    </dialog>
  );
}
