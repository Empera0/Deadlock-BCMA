import { DependencyList, useEffect, useState } from "react";

/** How long what something is worked out from has to stay as it is before it is worked out again, ms. */
const SETTLED_MS = 250;

/** Something worked out again once the player stops changing what it depends on; `null` until then, and when it fails. */
export function useSettled<T>(load: () => Promise<T>, deps: DependencyList): T | null {
  const [value, setValue] = useState<T | null>(null);
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      load()
        .then((v) => !stale && setValue(v))
        .catch(() => !stale && setValue(null));
    }, SETTLED_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return value;
}
