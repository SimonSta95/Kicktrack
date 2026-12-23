import type { ReactNode } from "react";
import { CircleAlert, LoaderCircle } from "lucide-react";
import { Button } from "./button";
import "./page-state.css";

type Props = {
  kind: "loading" | "error" | "empty";
  title: string;
  icon?: ReactNode;
  children?: ReactNode;
  retry?: () => void;
};

/** What a page or panel shows while it has nothing else to show. */
export function PageState({ kind, title, icon, children, retry }: Props) {
  const symbol = kind === "loading" ? <LoaderCircle size={22} className="page-state__spinner" /> : kind === "error" ? <CircleAlert size={22} /> : icon;
  return (
    <div className={`page-state is-${kind}`} role={kind === "error" ? "alert" : "status"}>
      {symbol ? <span aria-hidden>{symbol}</span> : null}
      <strong>{title}</strong>
      {children ? <p>{children}</p> : null}
      {retry ? <Button variant="secondary" className="h-9" onClick={retry}>Erneut versuchen</Button> : null}
    </div>
  );
}
