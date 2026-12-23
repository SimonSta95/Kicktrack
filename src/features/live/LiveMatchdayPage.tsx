import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { PageState } from "@/components/ui/PageState";
import { useQuery } from "@tanstack/react-query";
import { Activity, Clock3, Users, RefreshCw, Trophy, UserRound } from "lucide-react";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { formatBerlinTime, formatNumber, formatPoints } from "@/lib/format";
import { positionLabelOf } from "@/lib/positions";
import { getLiveMatchday } from "./api";
import "./live-matchday.css";

export function LiveMatchdayPage({ leagueId }: { leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const query = useQuery({
    queryKey: ["live-matchday", leagueId],
    queryFn: () => getLiveMatchday(leagueId),
    refetchInterval: 30_000,
    staleTime: 10_000,
    refetchOnWindowFocus: true,
  });

  if (query.isLoading) return <PageState kind="loading" title="Live-Spieltag wird geladen …" />;
  if (query.isError || !query.data) return <PageState kind="error" title="Live-Daten konnten nicht geladen werden." retry={() => query.refetch()} />;

  const data = query.data;
  const own = data.managers.find((manager) => manager.isSelf);
  const leader = data.managers[0];
  const activeManagers = data.managers.filter((manager) => manager.currentMatchdayPoints != null);
  const scoredPlayers = data.ownLineup.filter((player) => player.points != null);
  const ownLineupTotal = scoredPlayers.reduce((sum, player) => sum + (player.points ?? 0), 0);

  return (
    <section className="live-page">
      <PageHeader title={`Spieltag ${data.dayNumber ?? "live"}`} subtitle="Punkte aller Manager und deiner aufgestellten Spieler. Aktualisiert sich alle 30 Sekunden.">
        <button type="button" className="page-button" onClick={() => query.refetch()} disabled={query.isFetching}><RefreshCw className={query.isFetching ? "is-spinning" : ""} size={15}/>Jetzt aktualisieren</button>
      </PageHeader>

      <MetricStrip>
        <Metric icon={<Trophy size={16}/>} label="Live-Führung" value={leader?.name ?? "—"} hint={formatPoints(leader?.currentMatchdayPoints)} />
        <Metric icon={<UserRound size={16}/>} label="Dein Spieltag" value={formatPoints(own?.currentMatchdayPoints)} hint={own ? `Live-Rang ${data.managers.indexOf(own) + 1}` : "Eigener Manager nicht erkannt"} />
        <Metric icon={<Activity size={16}/>} label="Eigene Elf" value={formatPoints(scoredPlayers.length ? ownLineupTotal : null)} hint={`${scoredPlayers.length} von ${data.ownLineup.length} Spielern mit Punkten`} />
        <Metric icon={<Clock3 size={16}/>} label="Zuletzt aktualisiert" value={data.updatedAtUnix ? formatBerlinTime(data.updatedAtUnix) : "—"} hint={`${activeManagers.length}/${data.managers.length} Manager mit Punkten`} />
      </MetricStrip>

      <div className="live-grid">
        <section className="live-card">
          <header><div><Trophy size={15}/><span>Live-Ranking</span></div><small>Kickbase-Punkte</small></header>
          <div className="live-ranking">
            {data.managers.map((manager, index) => <div className={`live-manager${manager.isSelf ? " is-self" : ""}`} key={manager.id}>
              <strong className="live-rank">{index + 1}</strong>
              <span className="live-avatar">{manager.name.slice(0, 1).toUpperCase()}</span>
              <div><strong>{manager.name}</strong><small>Saisonrang {manager.place ?? "—"} · {formatNumber(manager.points)} Gesamtpunkte</small></div>
              <b>{formatPoints(manager.currentMatchdayPoints)}</b>
            </div>)}
          </div>
        </section>

        <section className="live-card">
          <header><div><Activity size={15}/><span>Deine Spieler</span></div><small>Aufstellung</small></header>
          {data.ownLineup.length ? <div className="live-players">
            {[...data.ownLineup].sort((a, b) => (b.points ?? -Infinity) - (a.points ?? -Infinity) || 0).map((player) => <button type="button" key={player.playerId} onClick={() => openPlayerDetail({ playerId: player.playerId, leagueId, context: { source: "other", label: "Live-Spieltag" } })}>
              <span className="live-player-position">{positionLabelOf(player.position)}</span>
              <div><strong>{player.name}</strong><small>{player.status && player.status > 0 ? "Status-Hinweis" : "Aufgestellt"}</small></div>
              <b className={player.points == null ? "is-missing" : player.points < 0 ? "is-negative" : ""}>{formatPoints(player.points)}</b>
            </button>)}
          </div> : <PageState kind="empty" icon={<Users size={22} />} title={data.ownLineupAvailable ? "Keine Aufstellung" : "Aufstellung nicht verfügbar"}>{data.ownLineupAvailable ? "Für diesen Spieltag ist keine Aufstellung von dir hinterlegt." : "Die Abfrage deiner Aufstellung ist fehlgeschlagen. Das Live-Ranking bleibt verfügbar."}</PageState>}
        </section>
      </div>
    </section>
  );
}
