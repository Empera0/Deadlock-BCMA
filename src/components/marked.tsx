import { ReactNode } from "react";

/** A line of text with its **bold** and `code` spans. */
export function marked(text: string): ReactNode[] {
  return text
    .split(/(\*\*[^*]+\*\*|`[^`]+`)/)
    .map((part, i) => (part.startsWith("**") ? <b key={i}>{part.slice(2, -2)}</b> : part.length > 2 && part.startsWith("`") ? <code key={i}>{part.slice(1, -1)}</code> : part));
}
