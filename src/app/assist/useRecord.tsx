// A part of the record of changes, loaded again whenever it may be different. What is shown stays
// while it loads.
import { useEffect, useRef, useState } from "react";
import { useAssist } from "../../core/assist";
import { useDigest } from "../../core/digest";
import { messageOf } from "../../core/types";

export function useRecord<T>(load: () => Promise<T>, key: string) {
  const version = useAssist((s) => s.version);
  const data = useDigest((s) => s.version);
  const [loaded, setLoaded] = useState<T | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const asked = useRef(0);

  useEffect(() => {
    const mine = ++asked.current;
    load().then(
      (found) => {
        if (mine !== asked.current) return;
        setLoaded(found);
        setFailed(null);
      },
      (error) => {
        if (mine === asked.current) setFailed(messageOf(error));
      },
    );
    // `key` stands for `load`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, version, data, attempt]);

  return { loaded, failed, retry: () => setAttempt((a) => a + 1) };
}

export function Loading() {
  return (
    <div className="skeleton" aria-busy="true" aria-label="Loading">
      <i />
      <i />
    </div>
  );
}
