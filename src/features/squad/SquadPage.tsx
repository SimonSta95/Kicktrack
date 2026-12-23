import { useMemo, useState } from "react";
import { type ColumnDef, type SortingState, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import { ImageDown, Search, UserPlus, UsersRound } from "lucide-react";
import { MarketDynamicsIndicator } from "@/components/market-dynamics/MarketDynamicsIndicator";
import { MvPredictionIndicator } from "@/components/mv-prediction/MvPredictionIndicator";
import { PlayerStatus } from "@/components/player-status/PlayerStatus";
import { PositionBadge } from "@/components/position-badge/PositionBadge";
import { DataTable } from "@/components/ui/DataTable";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { SegmentedFilter } from "@/components/ui/SegmentedFilter";
import { useAccountQuery } from "@/hooks/use-league-data";
import { formatCurrency, formatNumber, formatSignedCompactCurrency, toneOf } from "@/lib/format";
import { DEFAULT_SQUAD_LIMIT } from "@/lib/kickbase-rules";
import { compareNullableNumbers, isFiniteNumber, pointsPerMillion } from "@/lib/numbers";
import { POSITION_CODE, POSITION_FILTERS } from "@/lib/positions";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { useMarketDynamics } from "../analytics/use-market-dynamics";
import { useMvPredictions } from "../analytics/use-mv-predictions";
import { useMarketValueHistories, useRecentForms } from "../analytics/use-player-histories";
import { PortraitManagerDrawer } from "../assets/PortraitManagerDrawer";
import { MarketSparkline, RecentFormBars } from "../market/MarketMiniCharts";
import { usePlayerDetail } from "../player-detail/PlayerDetailProvider";
import type { PlayerPosition, SquadPlayer } from "./types";
import "./squad.css";

export function SquadPage({ players, leagueId }: { players: SquadPlayer[]; leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const [sorting, setSorting] = useState<SortingState>([{ id: "position", desc: false }]);
  const [query, setQuery] = useState("");
  const [position, setPosition] = useState<"ALL" | PlayerPosition>("ALL");
  const [portraitManagerOpen, setPortraitManagerOpen] = useState(false);
  const squadLimit = useAccountQuery(leagueId).data?.squadLimit ?? DEFAULT_SQUAD_LIMIT;
  const marketValues = useMemo(() => players.map(({ id, marketValue, marketValueChange24h }) => ({ playerId: id, marketValue, marketValueChange24h })), [players]);
  const playerIds = useMemo(() => players.map((player) => player.id), [players]);
  const { data: histories } = useMarketValueHistories(leagueId, playerIds);
  const { data: forms, isLoading: formsLoading } = useRecentForms(leagueId, playerIds);
  const dynamics = useMarketDynamics(leagueId, marketValues);
  const predictions = useMvPredictions(leagueId, marketValues);

  const columns = useMemo<ColumnDef<SquadPlayer>[]>(() => [
    {
      accessorKey: "name",
      header: "Spieler",
      cell: ({ row }) => {
        const teamLogo = getBundledTeamLogo(row.original.teamId) ?? row.original.teamLogoDataUrl;

        return (
          <div className="player-cell">
            <div className="player-cell__avatar" aria-hidden>
              {row.original.portraitDataUrl ? (
                <img src={row.original.portraitDataUrl} alt="" />
              ) : (
                <span>{row.original.name.slice(0, 1).toUpperCase()}</span>
              )}
            </div>
            <div className="player-cell__identity">
              <div className="player-cell__identity-header">
                {teamLogo ? (
                  <img
                    className="player-cell__team-logo"
                    src={teamLogo}
                    alt=""
                    aria-hidden
                  />
                ) : null}
                <span className="player-cell__name-block">
                  {row.original.firstName ? <span className="player-cell__first-name">{row.original.firstName}</span> : null}
                  <strong>{row.original.name}</strong>
                </span>
                <PlayerStatus
                  status={row.original.status}
                  statusList={row.original.statusList}
                  statusText={row.original.statusText}
                  playerId={row.original.id}
                  leagueId={leagueId}
                />
              </div>
            </div>
          </div>
        );
      },
    },
    {
      id: "position",
      accessorFn: (player) => POSITION_CODE[player.position],
      header: "Pos.",
      cell: ({ row }) => <PositionBadge position={row.original.position} />,
    },
    {
      accessorKey: "marketValue",
      header: "Marktwert",
      sortingFn: (a, b) => compareNullableNumbers(a.original.marketValue, b.original.marketValue),
      cell: ({ row }) => <NumericCell value={row.original.marketValue} format="currency" />,
    },
    {
      accessorKey: "marketValueChange24h",
      header: "24 Std.",
      sortingFn: (a, b) => compareNullableNumbers(a.original.marketValueChange24h, b.original.marketValueChange24h),
      cell: ({ row }) => <SignedValue value={row.original.marketValueChange24h} />,
    },
    {
      id: "mvHistory",
      header: "MW-Verlauf",
      enableSorting: false,
      cell: ({ row }) => <MarketSparkline points={histories?.[row.original.id] ?? []} prediction={predictions.byPlayer.get(row.original.id)} currentValue={row.original.marketValue} />,
    },
    {
      id: "prediction",
      header: "22 Uhr",
      enableSorting: false,
      cell: ({ row }) => <MvPredictionIndicator prediction={predictions.byPlayer.get(row.original.id)} quality={predictions.data?.quality} />,
    },
    {
      id: "dynamics",
      header: "Dynamik",
      enableSorting: false,
      cell: ({ row }) => <MarketDynamicsIndicator dynamics={dynamics.get(row.original.id)} />,
    },
    {
      accessorKey: "marketValueGainLoss",
      header: "MW +/-",
      sortingFn: (a, b) => compareNullableNumbers(a.original.marketValueGainLoss, b.original.marketValueGainLoss),
      cell: ({ row }) => <SignedValue value={row.original.marketValueGainLoss} />,
    },
    {
      accessorKey: "pointsTotal",
      header: "Punkte",
      sortingFn: (a, b) => compareNullableNumbers(a.original.pointsTotal, b.original.pointsTotal),
      cell: ({ row }) => <NumericCell value={row.original.pointsTotal} />,
    },
    {
      accessorKey: "averagePoints",
      header: "Ø Pkt.",
      sortingFn: (a, b) => compareNullableNumbers(a.original.averagePoints, b.original.averagePoints),
      cell: ({ row }) => <NumericCell value={row.original.averagePoints} decimals={1} />,
    },
    {
      id: "recentForm",
      header: "Form",
      enableSorting: false,
      cell: ({ row }) => <RecentFormBars entries={forms?.forms[row.original.id]} loading={formsLoading} unavailable={forms?.unavailablePlayerIds.includes(row.original.id)} />,
    },
    {
      id: "pointsPerMillion",
      accessorFn: (player) => pointsPerMillion(player.averagePoints, player.marketValue) ?? undefined,
      header: "Pkt/Mio",
      sortingFn: "basic", sortUndefined: "last",
      cell: ({ row }) => <NumericCell value={pointsPerMillion(row.original.averagePoints, row.original.marketValue)} decimals={1} />,
    },
  ], [dynamics, histories, leagueId, predictions.byPlayer, predictions.data?.quality, forms, formsLoading]);

  const filteredPlayers = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase("de-DE");
    return players.filter((player) => {
      const matchesPosition = position === "ALL" || player.position === position;
      const matchesQuery = !needle || player.name.toLocaleLowerCase("de-DE").includes(needle);
      return matchesPosition && matchesQuery;
    });
  }, [players, position, query]);

  const freeSlots = Math.max(squadLimit - players.length, 0);
  const showRosterSlots = position === "ALL" && query.trim() === "";

  const table = useReactTable({
    data: filteredPlayers,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  const totals = useMemo(() => {
    const knownMarketValues = players.map((player) => player.marketValue).filter(isFiniteNumber);
    const knownChanges = players.map((player) => player.marketValueChange24h).filter(isFiniteNumber);
    const knownAverages = players.map((player) => player.averagePoints).filter(isFiniteNumber);

    return {
      marketValue: knownMarketValues.reduce((sum, value) => sum + value, 0),
      change24h: knownChanges.reduce((sum, value) => sum + value, 0),
      averagePoints:
        knownAverages.length > 0
          ? knownAverages.reduce((sum, value) => sum + value, 0) / knownAverages.length
          : null,
    };
  }, [players]);

  return (
    <section className="squad-page">
      <PageHeader title="Kader" subtitle="Dein aktueller Kader auf einen Blick.">
        <button type="button" className="page-button" onClick={() => setPortraitManagerOpen(true)}><ImageDown size={15}/>Spielerbilder</button>
        <div className={`squad-page__count ${players.length >= squadLimit ? "is-full" : ""}`}>
          <UsersRound size={16} />
          <span><strong>{players.length} / {squadLimit}</strong> Spieler</span>
          <small>{freeSlots} frei</small>
        </div>
      </PageHeader>

      <MetricStrip>
        <Metric label="Kaderwert" value={formatCurrency(totals.marketValue)} />
        <Metric label="Veränderung 24 Std." value={formatSignedCompactCurrency(totals.change24h)} tone={toneOf(totals.change24h)} />
        <Metric label="Ø Punkte" value={formatNumber(totals.averagePoints, 1)} />
      </MetricStrip>

      <div className="squad-toolbar">
        <SegmentedFilter label="Nach Position filtern" options={POSITION_FILTERS} value={position} onChange={setPosition} />

        <label className="squad-search">
          <Search size={15} aria-hidden />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Spieler suchen …"
            aria-label="Spieler suchen"
          />
        </label>
      </div>

      <div className="squad-table-frame">
        <DataTable
          table={table}
          className="squad-table"
          rowClassName={() => "squad-player-row"}
          rowLabel={(player) => `${player.name} öffnen`}
          onRowClick={(player) => openPlayerDetail({ playerId: player.id, leagueId, context: { source: "squad", label: "Dein Kader" } })}
        >
          {showRosterSlots
            ? Array.from({ length: freeSlots }, (_, index) => (
                <tr className="squad-slot-row" key={`free-slot-${index}`}>
                  {/* No colSpan: it would also reserve room for hidden columns. */}
                  <td>
                    <div className="squad-slot">
                      <UserPlus size={14} aria-hidden />
                      <span>Freier Kaderplatz</span>
                      <small>Slot {players.length + index + 1} / {squadLimit}</small>
                    </div>
                  </td>
                </tr>
              ))
            : null}
        </DataTable>

        {filteredPlayers.length === 0 && !showRosterSlots ? (
          <div className="squad-empty">Keine Spieler passen zu deinem Filter.</div>
        ) : null}
      </div>
      {portraitManagerOpen ? <PortraitManagerDrawer leagueId={leagueId} onClose={() => setPortraitManagerOpen(false)} /> : null}
    </section>
  );
}

function NumericCell({ value, format, decimals = 0 }: { value: number | null; format?: "currency"; decimals?: number }) {
  if (value == null) return <span className="table-null">—</span>;
  return <span className="table-number">{format === "currency" ? formatCurrency(value) : formatNumber(value, decimals)}</span>;
}

function SignedValue({ value }: { value: number | null }) {
  if (value == null) return <span className="table-null">—</span>;
  return <span className={`table-number tone-${toneOf(value)}`}>{formatSignedCompactCurrency(value)}</span>;
}
