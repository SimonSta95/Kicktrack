import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { TrendingDown, TrendingUp } from "lucide-react";
import { PageState } from "@/components/ui/PageState";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { formatCompactCurrency, formatSignedCurrency, formatSignedPercent, toneOf } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { getDailyMovers, pickMovers, type DailyMover, type MoverScope } from "./daily-movers-api";

const SCOPES: Array<{ value: MoverScope; label: string }> = [
  { value: "all", label: "Liga & Markt" },
  { value: "market", label: "Transfermarkt" },
  { value: "mine", label: "Mein Kader" },
];

/** Biggest market value steps of the last refresh. */
export function DailyMoversPanel({ leagueId }: { leagueId: string }) {
  const [scope, setScope] = useState<MoverScope>("all");
  const query = useQuery({
    queryKey: ["league", "daily-movers", leagueId],
    queryFn: () => getDailyMovers(leagueId),
    staleTime: 10 * 60_000,
  });
  const { winners, losers } = pickMovers(query.data?.players ?? [], scope);
  const missing = query.data ? query.data.managerCount - query.data.loadedManagerCount : 0;

  return (
    <section className="overview-panel overview-panel--wide">
      <header>
        <div><TrendingUp size={16} /><span>Gewinner und Verlierer des Tages</span></div>
        <SegmentedFilter label="Spieler auswählen" options={SCOPES} value={scope} onChange={setScope} />
      </header>
      {query.isLoading ? <PageState kind="loading" title="Marktwerte der Liga werden geladen …" />
        : query.isError ? <PageState kind="error" title="Die Marktwerte konnten nicht geladen werden." retry={() => query.refetch()} />
          : (
            <div className="overview-movers">
              <MoverList title="Gewinner" icon={<TrendingUp size={15} />} movers={winners} leagueId={leagueId} />
              <MoverList title="Verlierer" icon={<TrendingDown size={15} />} movers={losers} leagueId={leagueId} />
            </div>
          )}
      {missing > 0 ? <p className="overview-panel__note">{missing === 1 ? "Ein Managerkader konnte" : `${missing} Managerkader konnten`} nicht geladen werden und fehlt in dieser Liste.</p> : null}
    </section>
  );
}

function MoverList({ title, icon, movers, leagueId }: { title: string; icon: ReactNode; movers: DailyMover[]; leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  return (
    <div>
      <h3>{icon}{title}</h3>
      {movers.length ? movers.map((player) => {
        const logo = getBundledTeamLogo(player.teamId);
        const before = player.marketValue - player.change;
        return (
          <button type="button" className="overview-mover" key={player.playerId} onClick={() => openPlayerDetail({ playerId: player.playerId, leagueId, context: { source: "other", label: "Übersicht" } })}>
            <span className="overview-mover__logo">{logo ? <img src={logo} alt="" /> : null}</span>
            <span className="overview-mover__name">
              <strong>{player.name}</strong>
              <small>{formatCompactCurrency(player.marketValue)} · {ownerLabel(player)}</small>
            </span>
            <span className="overview-mover__change">
              <b className={`is-${toneOf(player.change)}`}>{formatSignedCurrency(player.change)}</b>
              <small>{before > 0 ? formatSignedPercent(player.change / before * 100) : null}</small>
            </span>
          </button>
        );
      }) : <p className="overview-empty">Keine Spieler in dieser Auswahl.</p>}
    </div>
  );
}

function ownerLabel(player: DailyMover) {
  const owner = player.ownerIsSelf ? "Dein Kader" : player.ownerName ?? "Kickbase";
  return player.onMarket ? `${owner} · auf dem Markt` : owner;
}
