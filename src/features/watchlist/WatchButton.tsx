import { Star } from "lucide-react";
import { errorMessage } from "@/lib/error-message";
import { useToggleWatch, useWatchedPlayerIds } from "./use-watchlist";
import "./watch-button.css";

export function WatchButton({ leagueId, playerId, playerName, showLabel = false }: {
  leagueId: string;
  playerId: string;
  playerName: string;
  showLabel?: boolean;
}) {
  const watched = useWatchedPlayerIds(leagueId).has(playerId);
  const toggle = useToggleWatch(leagueId);
  const action = watched ? "Von der Merkliste nehmen" : "Auf die Merkliste setzen";
  const failure = toggle.isError ? errorMessage(toggle.error, "Die Merkliste konnte nicht geändert werden.") : null;

  return (
    <button
      type="button"
      className={`watch-button${watched ? " is-watched" : ""}${showLabel ? " has-label" : ""}${failure ? " is-error" : ""}`}
      aria-pressed={watched}
      aria-label={`${playerName}: ${action}`}
      title={failure ?? action}
      disabled={toggle.isPending}
      onClick={(event) => {
        event.stopPropagation();
        toggle.mutate({ playerId, playerName, watched });
      }}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <Star size={15} fill={watched ? "currentColor" : "none"} />
      {showLabel ? <span>{failure ?? (watched ? "Gemerkt" : "Merken")}</span> : null}
    </button>
  );
}
