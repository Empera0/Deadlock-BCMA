import { useEffect, useRef, useSyncExternalStore } from "react";

/** A hook that tells whether the screen is like `query`, and keeps up with it. */
const media = (query: string) => {
  const screen = window.matchMedia(query);
  const watch = (changed: () => void) => {
    screen.addEventListener("change", changed);
    return () => screen.removeEventListener("change", changed);
  };
  return () => useSyncExternalStore(watch, () => screen.matches);
};

/** Whether the app is shown on a phone, or in a window as narrow as one: as narrow as the styles' part on phones.
 *  The window on Windows never gets there, the browser version does. */
export const usePhone = media("(max-width: 760px)");

/** Whether the window is too narrow for two things beside each other. */
export const useNarrow = media("(max-width: 1000px)");

/** Whether fingers do the clicking. They can't point at a thing without pressing it, and have no right button. */
export const useTouch = media("(hover: none)");

/** The ref for a row of buttons wider than a phone: the chosen one, which is `on`, stays in view. */
export function useShown<T extends HTMLElement>(chosen: unknown) {
  const row = useRef<T>(null);
  useEffect(() => {
    const on = row.current?.querySelector<HTMLElement>(".on");
    if (!row.current || !on) return;
    const [box, button] = [row.current.getBoundingClientRect(), on.getBoundingClientRect()];
    row.current.scrollBy({ left: button.left + button.width / 2 - box.left - box.width / 2, behavior: "smooth" });
  }, [chosen]);
  return row;
}
