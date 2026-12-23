import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { getInwardFloatingPosition } from "@/lib/floating-position";

/** Keeps a fixed panel next to its trigger while it is open. */
export function useFloatingPanel(open: boolean) {
  const triggerRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const [panelStyle, setPanelStyle] = useState<CSSProperties>(HIDDEN);

  useLayoutEffect(() => {
    if (!open) return;
    const panel = panelRef.current;
    const update = () => {
      if (!triggerRef.current || !panel) return;
      setPanelStyle(getInwardFloatingPosition(
        triggerRef.current.getBoundingClientRect(),
        panel.getBoundingClientRect(),
        { margin: 12, gap: 8 },
      ));
    };
    update();
    // The content can grow after opening, e.g. when details finish loading.
    const observer = new ResizeObserver(update);
    if (panel) observer.observe(panel);
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
      setPanelStyle(HIDDEN);
    };
  }, [open]);

  return { triggerRef, panelRef, panelStyle };
}

const HIDDEN: CSSProperties = { left: 0, top: 0, visibility: "hidden" };
