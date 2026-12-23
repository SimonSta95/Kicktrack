import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { useEscapeKey } from "@/hooks/use-escape-key";
import "./side-drawer.css";

const FOCUSABLE = "a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])";

type Props = {
  label: string;
  className: string;
  onClose: () => void;
  children: ReactNode;
};

/**
 * Modal panel at the side of the window. Closes on Escape and on a click next
 * to it, keeps the keyboard focus inside and returns it to where it came from.
 */
export function SideDrawer({ label, className, onClose, children }: Props) {
  const drawerRef = useRef<HTMLElement>(null);
  useEscapeKey(onClose);

  useEffect(() => {
    const previous = document.activeElement;
    const drawer = drawerRef.current;
    // An autofocused field inside the drawer keeps the focus.
    if (drawer && !drawer.contains(previous)) drawer.focus();
    return () => {
      if (previous instanceof HTMLElement && !drawer?.contains(previous)) previous.focus();
    };
  }, []);

  function keepFocusInside(event: KeyboardEvent<HTMLElement>) {
    if (event.key !== "Tab" || !drawerRef.current) return;
    const items = [...drawerRef.current.querySelectorAll<HTMLElement>(FOCUSABLE)];
    const first = items[0];
    const last = items[items.length - 1];
    if (!first || !last) return;
    const active = document.activeElement;
    if (event.shiftKey && (active === first || active === drawerRef.current)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && active === last) {
      event.preventDefault();
      first.focus();
    }
  }

  return (
    <div className="side-drawer-layer" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <aside ref={drawerRef} className={`side-drawer ${className}`} role="dialog" aria-modal="true" aria-label={label} tabIndex={-1} onKeyDown={keepFocusInside}>
        {children}
      </aside>
    </div>
  );
}
