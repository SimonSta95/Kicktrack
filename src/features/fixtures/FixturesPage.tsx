import { useMemo, useState } from "react";
import { PageHeader } from "@/components/ui/PageHeader";
import { PageState } from "@/components/ui/PageState";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { CalendarRange } from "lucide-react";
import type { FixtureRating } from "@/features/analytics/fixture-rating";
import { useFixtureOutlook } from "@/features/analytics/use-fixture-outlook";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { useSquadQuery } from "@/hooks/use-league-data";
import type { PlayerPosition, SquadPlayer } from "@/features/squad/types";
import { errorMessage } from "@/lib/error-message";
import { formatNumber } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { buildFixtureGrid } from "./fixture-grid";
import "./fixtures.css";

const GROUPS: Array<{ label: string; position: number; positions: PlayerPosition[]; basis: string }> = [
  { label: "Tor & Abwehr", position: 2, positions: ["GOALKEEPER", "DEFENDER"], basis: "wie viele Tore der Gegner schießt" },
  { label: "Mittelfeld", position: 3, positions: ["MIDFIELDER"], basis: "wie viele Tore der Gegner schießt und kassiert" },
  { label: "Sturm", position: 4, positions: ["FORWARD"], basis: "wie viele Tore der Gegner kassiert" },
];

const QUALITY_LABEL = { LOW: "geringe Datenbasis", MEDIUM: "mittlere Datenbasis", HIGH: "hohe Datenbasis" };

export function FixturesPage({ leagueId }: { leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const [group, setGroup] = useState(GROUPS[0]);
  const outlook = useFixtureOutlook();
  const squadQuery = useSquadQuery(leagueId);
  const grid = useMemo(() => buildFixtureGrid(outlook.data?.fixturesByTeam ?? {}, group.position), [group.position, outlook.data]);
  const ownPlayers = useMemo(() => {
    const byTeam = new Map<string, SquadPlayer[]>();
    for (const player of squadQuery.data?.players ?? []) {
      if (!player.teamId || !group.positions.includes(player.position)) continue;
      byTeam.set(player.teamId, [...(byTeam.get(player.teamId) ?? []), player]);
    }
    return byTeam;
  }, [group.positions, squadQuery.data]);

  if (outlook.isLoading) return <PageState kind="loading" title="Spielplan wird geladen …" />;
  if (!outlook.data) {
    return (
      <PageState kind="error" title="Der Spielplan konnte nicht geladen werden." retry={() => outlook.refetch()}>
        {errorMessage(outlook.error, "Kickbase hat die Anfrage nicht wie erwartet beantwortet.")}
      </PageState>
    );
  }

  const hasOpen = grid.rows.some((row) => row.open.length > 0);
  return (
    <section className="fixtures-page">
      <PageHeader
        title="Gegnerstärke"
        subtitle={<>Wie günstig die nächsten Spiele für {group.label} sind, von 1 (schwer) bis 10 (günstig). Grundlage ist, {group.basis}; ein Heimspiel zählt etwas mehr.</>}
      >
        <small className="fixtures-basis">{QUALITY_LABEL[outlook.data.dataQuality]} · {outlook.data.completedMatches} Spiele</small>
      </PageHeader>

      <div className="fixtures-toolbar">
        <SegmentedFilter
          label="Position wählen"
          options={GROUPS.map((item) => ({ value: item.position, label: item.label }))}
          value={group.position}
          onChange={(position) => setGroup(GROUPS.find((item) => item.position === position) ?? GROUPS[0])}
        />
        <div className="fixtures-legend" aria-hidden><span>schwer</span><i /><span>günstig</span></div>
      </div>

      {grid.rows.length === 0 ? <PageState kind="empty" icon={<CalendarRange size={22} />} title="Keine kommenden Spiele gefunden">Sobald Kickbase den nächsten Spielplan liefert, erscheint er hier.</PageState> : (
        <div className="fixtures-frame">
          <table className="fixtures-table">
            <thead>
              <tr>
                <th scope="col">Verein</th>
                <th scope="col" className="is-average">Ø</th>
                {hasOpen ? <th scope="col" title="Nachholspiele und Reste des laufenden Spieltags">Noch offen</th> : null}
                {grid.matchdays.map((day) => <th scope="col" key={day}>ST {day}</th>)}
                <th scope="col" className="is-players">Deine Spieler</th>
              </tr>
            </thead>
            <tbody>
              {grid.rows.map((row) => {
                const players = ownPlayers.get(row.teamId) ?? [];
                const logo = getBundledTeamLogo(row.teamId);
                return (
                  <tr key={row.teamId}>
                    <th scope="row"><span className="fixtures-team">{logo ? <img src={logo} alt="" /> : null}{row.teamName}</span></th>
                    <td className="is-average">{formatNumber(row.average, 1)}</td>
                    {hasOpen ? <td>{row.open.map((item) => <FixtureCell key={item.matchId} item={item} showDay />)}</td> : null}
                    {row.cells.map((item, index) => <td key={grid.matchdays[index]}>{item ? <FixtureCell item={item} /> : <span className="fixtures-none">—</span>}</td>)}
                    <td className="is-players">
                      {players.map((player) => (
                        <button type="button" key={player.id} onClick={() => openPlayerDetail({ playerId: player.id, leagueId, context: { source: "other", label: "Gegnerstärke" } })}>{player.name}</button>
                      ))}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

function FixtureCell({ item, showDay = false }: { item: FixtureRating; showDay?: boolean }) {
  // Distance from the neutral 5.5, 0–100 % of the respective colour.
  const strength = Math.round(Math.abs(item.favorability - 5.5) / 4.5 * 100);
  const pole = item.favorability >= 5.5 ? "var(--fixture-good)" : "var(--fixture-hard)";
  const venue = item.isHome ? "Heim" : "Auswärts";
  return (
    <span
      className="fixtures-cell"
      style={{ background: `color-mix(in oklab, ${pole} ${strength}%, var(--fixture-neutral))` }}
      title={`Spieltag ${item.dayNumber}: ${venue} gegen ${item.opponentName} · ${formatNumber(item.favorability, 1)} (${item.label})`}
    >
      <strong>{formatNumber(item.favorability, 1)}</strong>
      <small>{item.opponentName} <abbr title={venue}>{item.isHome ? "H" : "A"}</abbr>{showDay ? ` · ST ${item.dayNumber}` : ""}</small>
    </span>
  );
}
