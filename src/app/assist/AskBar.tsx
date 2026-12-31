// The instruction box, in every view, with what the requests need from the owner beside it.
import { ArrowUp, CircleHelp, LoaderCircle, Sparkles } from "lucide-react";
import { needsOwner, useAssist } from "../../core/assist";

export function AskBar() {
  const draft = useAssist((s) => s.draft);
  const sending = useAssist((s) => s.sending);
  const requests = useAssist((s) => s.requests);
  const open = useAssist((s) => s.open);
  const waiting = requests?.filter(needsOwner) ?? [];
  const working = requests?.find((r) => r.state === "working");

  return (
    <div className="ask-row">
      <form
        className="ask card"
        onSubmit={(e) => {
          e.preventDefault();
          void useAssist.getState().send();
        }}
      >
        <Sparkles className="icon" size={17} />
        <input
          id="ask"
          value={draft}
          aria-label="Instruction or question for Envoy"
          placeholder="Tell Envoy what to do, or ask about what it collected"
          autoComplete="off"
          onChange={(e) => useAssist.setState({ draft: e.target.value })}
        />
        {waiting.length > 0 ? (
          <button
            type="button"
            className="btn ask-state attention"
            onClick={() => useAssist.getState().show("requests", waiting[0].id)}
          >
            <CircleHelp size={15} />
            {waiting.length === 1 ? "1 needs you" : `${waiting.length} need you`}
          </button>
        ) : (
          working &&
          !open && (
            <button
              type="button"
              className="btn ask-state"
              onClick={() => useAssist.getState().show("requests", working.id)}
            >
              <LoaderCircle className="spin" size={14} aria-hidden />
              Working
            </button>
          )
        )}
        <button
          type="submit"
          className="btn ghost icon send"
          aria-label="Send"
          data-tooltip="Send (Enter)"
          disabled={!draft.trim() || sending}
        >
          <ArrowUp size={17} />
        </button>
      </form>
    </div>
  );
}
