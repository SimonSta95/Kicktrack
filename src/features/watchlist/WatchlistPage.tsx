import { useEffect, useState } from "react";
import { PageHeader } from "@/components/ui/PageHeader";
import { PageState } from "@/components/ui/PageState";
import { BellRing, CheckCheck, Clock3, HeartPulse, ShoppingBag, Star, TrendingUp, type LucideIcon } from "lucide-react";
import { PlayerStatus } from "@/components/player-status/PlayerStatus";
import { PositionBadge } from "@/components/position-badge/PositionBadge";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { errorMessage } from "@/lib/error-message";
import { formatBerlinDateTime, formatCurrency, formatDuration, formatNumber, formatSignedCurrency, toneOf } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import type { WatchAlert, WatchlistPlayer } from "./types";
import { useMarkWatchlistRead, useWatchlist } from "./use-watchlist";
import { WatchButton } from "./WatchButton";
import "./watchlist.css";

const ALERT_ICONS: Record<string, LucideIcon> = {
  LISTED: ShoppingBag,
  EXPIRING: Clock3,
  STATUS: HeartPulse,
  VALUE: TrendingUp,
};

export function WatchlistPage({ leagueId }: { leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const query = useWatchlist(leagueId);
  const markRead = useMarkWatchlistRead(leagueId);
  const now = useNow();
  const open = (playerId: string) => openPlayerDetail({ playerId, leagueId, context: { source: "other", label: "Merkliste" } });

  if (query.isLoading) return <PageState kind="loading" title="Merkliste wird geladen …" />;
  if (!query.data) {
    return (
      <PageState kind="error" title="Die Merkliste konnte nicht geladen werden." retry={() => query.refetch()}>
        {errorMessage(query.error, "Kickbase hat die Anfrage nicht wie erwartet beantwortet.")}
      </PageState>
    );
  }

  const { players, alerts } = query.data;
  const unread = alerts.filter((alert) => !alert.read).length;

  return (
    <section className="watchlist-page">
      <PageHeader title="Merkliste" subtitle="KickTrack prüft deine gemerkten Spieler alle 5 Minuten, solange die App läuft, und meldet neue Angebote, ablaufende Angebote, Statuswechsel und große Marktwertsprünge." />

      {query.isError ? <p className="watchlist-warning">Die letzte Aktualisierung ist fehlgeschlagen. Du siehst den Stand von davor.</p> : null}

      {players.length === 0 ? (
        <PageState kind="empty" icon={<Star size={22} />} title="Noch keine Spieler gemerkt">Klicke im Markt oder auf einer Spielerseite auf den Stern.</PageState>
      ) : (
        <div className="watchlist-layout">
          <section className="watchlist-card">
            <header><span><Star size={16} />Gemerkte Spieler</span><small>{players.length} von 30</small></header>
            <table className="watchlist-table">
              <thead><tr><th>Spieler</th><th>Pos.</th><th className="is-number">Marktwert</th><th className="is-number">24 Std.</th><th className="is-number">Ø Punkte</th><th>Transfermarkt</th><th aria-label="Merken" /></tr></thead>
              <tbody>{players.map((player) => <PlayerRow key={player.playerId} player={player} leagueId={leagueId} now={now} onOpen={open} />)}</tbody>
            </table>
          </section>

          <section className="watchlist-card">
            <header>
              <span><BellRing size={16} />Hinweise</span>
              {unread ? (
                <button type="button" disabled={markRead.isPending} onClick={() => markRead.mutate(alerts[0].id)}><CheckCheck size={14} />Alle gelesen</button>
              ) : <small>Keine neuen</small>}
            </header>
            {alerts.length ? (
              <ul className="watchlist-alerts">{alerts.map((alert) => <AlertRow key={alert.id} alert={alert} onOpen={open} />)}</ul>
            ) : <p className="watchlist-empty">Noch keine Hinweise. Verglichen wird ab dem Zeitpunkt, an dem du einen Spieler merkst.</p>}
          </section>
        </div>
      )}
    </section>
  );
}

function PlayerRow({ player, leagueId, now, onOpen }: { player: WatchlistPlayer; leagueId: string; now: number; onOpen: (playerId: string) => void }) {
  const logo = getBundledTeamLogo(player.teamId);
  return (
    <tr onClick={() => onOpen(player.playerId)}>
      <td>
        <div className="watchlist-player">
          <span className="watchlist-player__portrait">{player.portraitDataUrl ? <img src={player.portraitDataUrl} alt="" /> : player.name.slice(0, 1).toUpperCase()}</span>
          {logo ? <img className="watchlist-player__team" src={logo} alt="" aria-hidden /> : null}
          <button type="button" className="watchlist-player__name" onClick={(event) => { event.stopPropagation(); onOpen(player.playerId); }}>
            {player.firstName ? <small>{player.firstName}</small> : null}
            <strong>{player.name}</strong>
          </button>
          <PlayerStatus status={player.status} statusList={player.statusList} statusText={player.statusText} playerId={player.playerId} leagueId={leagueId} />
        </div>
      </td>
      <td><PositionBadge position={player.position} /></td>
      <td className="is-number">{player.marketValue == null ? "—" : formatCurrency(player.marketValue)}</td>
      <td className={`is-number is-${toneOf(player.marketValueChange24h)}`}>{player.marketValueChange24h == null ? "—" : formatSignedCurrency(player.marketValueChange24h)}</td>
      <td className="is-number">{player.averagePoints == null ? "—" : formatNumber(player.averagePoints, 1)}</td>
      <td><MarketState player={player} now={now} /></td>
      <td><WatchButton leagueId={leagueId} playerId={player.playerId} playerName={player.name} /></td>
    </tr>
  );
}

function MarketState({ player, now }: { player: WatchlistPlayer; now: number }) {
  if (!player.available) return <span className="watchlist-market is-missing">Gerade keine Daten</span>;
  if (!player.listed) return <span className="watchlist-market">Nicht gelistet</span>;
  const remaining = player.listingExpiresAt == null ? null : Math.max(player.listingExpiresAt - now, 0);
  return (
    <span className="watchlist-market is-listed">
      <strong>{player.price == null ? "Gelistet" : formatCurrency(player.price)}</strong>
      {remaining == null ? null : <small className={remaining <= 3600 ? "is-soon" : undefined}>{remaining === 0 ? "abgelaufen" : `noch ${formatDuration(remaining)}`}</small>}
    </span>
  );
}

function AlertRow({ alert, onOpen }: { alert: WatchAlert; onOpen: (playerId: string) => void }) {
  const Icon = ALERT_ICONS[alert.kind] ?? BellRing;
  return (
    <li>
      <button type="button" className={alert.read ? undefined : "is-unread"} onClick={() => onOpen(alert.playerId)}>
        <Icon size={16} aria-hidden />
        <span><strong>{alert.playerName}</strong>{alert.message}</span>
        <time dateTime={new Date(alert.createdAt * 1000).toISOString()}>{alert.read ? null : <b>Neu</b>}{formatBerlinDateTime(alert.createdAt)}</time>
      </button>
    </li>
  );
}

/** Current time in Unix seconds, refreshed often enough for a minute display. */
function useNow() {
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Math.floor(Date.now() / 1000)), 30_000);
    return () => window.clearInterval(timer);
  }, []);
  return now;
}
