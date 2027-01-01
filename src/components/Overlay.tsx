import { ReactNode, useEffect } from "react";
import { createPortal } from "react-dom";

interface Props {
  className?: string;
  onClose: () => void;
  children: ReactNode;
}

/** A dialog over the whole window, wherever in the page it is opened from. A click beside it or Escape closes it. */
export default function Overlay({ className, onClose, children }: Props) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return createPortal(
    <div
      className={"overlay" + (className ? ` ${className}` : "")}
      onClick={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget) onClose();
      }}
    >
      {children}
    </div>,
    document.body,
  );
}
