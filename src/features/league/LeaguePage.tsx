import { useMemo, useState } from "react";
import { type ColumnDef, type SortingState, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import { Crown, Search, Trophy, UsersRound } from "lucide-react";
import { DataTable } from "@/components/ui/DataTable";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { formatCompactCurrency, formatCurrency, formatNumber, formatSignedCompactCurrency, toneOf } from "@/lib/format";
import { compareNullableNumbers, isFiniteNumber } from "@/lib/numbers";
import type { LeagueManager } from "./types";
import { ManagerSquadDrawer } from "./ManagerSquadDrawer";
import "./league.css";

const columns: ColumnDef<LeagueManager>[] = [
  {
    accessorKey: "place",
    header: "Rang",
    sortingFn: (a, b) => compareNullableNumbers(a.original.place, b.original.place),
    cell: ({ row }) => (
      <span className={`league-rank${row.original.place === 1 ? " is-first" : ""}`}>
        {row.original.place ?? "—"}
      </span>
    ),
  },
  {
    accessorKey: "name",
    header: "Manager",
    cell: ({ row }) => (
      <div className="manager-cell">
        <span className="manager-cell__avatar" aria-hidden>
          {row.original.name.slice(0, 1).toUpperCase()}
        </span>
        <div className="manager-cell__name">
          <strong>{row.original.name}</strong>
          {row.original.isSelf ? <span className="manager-cell__self">DU</span> : null}
        </div>
      </div>
    ),
  },
  {
    accessorKey: "teamValue",
    header: "Teamwert",
    sortingFn: (a, b) => compareNullableNumbers(a.original.teamValue, b.original.teamValue),
    cell: ({ row }) => <NumericCell value={row.original.teamValue} format="currency" />,
  },
  {
    accessorKey: "profit",
    header: "Profit",
    sortingFn: (a, b) => compareNullableNumbers(a.original.profit, b.original.profit),
    cell: ({ row }) => <SignedCurrency value={row.original.profit} />,
  },
  {
    accessorKey: "points",
    header: "Punkte",
    sortingFn: (a, b) => compareNullableNumbers(a.original.points, b.original.points),
    cell: ({ row }) => <NumericCell value={row.original.points} />,
  },
  {
    accessorKey: "currentMatchdayPoints",
    header: "ST-Pkt.",
    sortingFn: (a, b) => compareNullableNumbers(a.original.currentMatchdayPoints, b.original.currentMatchdayPoints),
    cell: ({ row }) => <NumericCell value={row.original.currentMatchdayPoints} />,
  },
  {
    accessorKey: "averagePoints",
    header: "Ø Pkt.",
    sortingFn: (a, b) => compareNullableNumbers(a.original.averagePoints, b.original.averagePoints),
    cell: ({ row }) => <NumericCell value={row.original.averagePoints} decimals={1} />,
  },
  {
    accessorKey: "matchdayWins",
    header: "ST-Siege",
    sortingFn: (a, b) => compareNullableNumbers(a.original.matchdayWins, b.original.matchdayWins),
    cell: ({ row }) => <NumericCell value={row.original.matchdayWins} />,
  },
];

export function LeaguePage({
  managers,
  leagueId,
}: {
  managers: LeagueManager[];
  leagueId: string;
}) {
  const [sorting, setSorting] = useState<SortingState>([{ id: "place", desc: false }]);
  const [query, setQuery] = useState("");
  const [selectedManager, setSelectedManager] = useState<LeagueManager | null>(null);

  const filtered = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase("de-DE");
    return needle
      ? managers.filter((manager) => manager.name.toLocaleLowerCase("de-DE").includes(needle))
      : managers;
  }, [managers, query]);

  const table = useReactTable({
    data: filtered,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  const stats = useMemo(() => {
    const values = managers.map((manager) => manager.teamValue).filter(isFiniteNumber);
    const leader = [...managers]
      .filter((manager) => manager.place != null)
      .sort((a, b) => (a.place ?? 999999) - (b.place ?? 999999))[0] ?? null;
    return {
      averageTeamValue: values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : null,
      leader,
    };
  }, [managers]);

  return (
    <section className="league-page">
      <PageHeader title="Liga" subtitle="Rangliste und Manager deiner aktiven Liga." />

      <MetricStrip>
        <Metric icon={<UsersRound />} label="Manager" value={formatNumber(managers.length)} />
        <Metric icon={<Trophy />} label="Ø Teamwert" value={formatCompactCurrency(stats.averageTeamValue)} />
        <Metric
          icon={<Crown />}
          label="Führender"
          value={stats.leader?.name ?? "—"}
          hint={stats.leader?.points == null ? undefined : `${formatNumber(stats.leader.points)} Punkte`}
        />
      </MetricStrip>

      <div className="league-toolbar">
        <div className="league-toolbar__hint">Managerübersicht</div>
        <label className="league-search">
          <Search size={16} aria-hidden />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Manager suchen …"
            aria-label="Manager suchen"
          />
        </label>
      </div>

      <div className="league-table-frame">
          <DataTable
            table={table}
            className="league-table"
            rowClassName={(manager) => manager.isSelf ? "is-self is-clickable" : "is-clickable"}
            rowLabel={(manager) => `Kader von ${manager.name} öffnen`}
            onRowClick={setSelectedManager}
          />
      </div>

      {selectedManager ? <ManagerSquadDrawer leagueId={leagueId} manager={selectedManager} onClose={() => setSelectedManager(null)} /> : null}
    </section>
  );
}

function NumericCell({ value, format, decimals = 0 }: { value: number | null; format?: "currency"; decimals?: number }) {
  if (value == null) return <span className="league-value-empty">—</span>;
  return <span className="league-value">{format === "currency" ? formatCurrency(value) : formatNumber(value, decimals)}</span>;
}

function SignedCurrency({ value }: { value: number | null }) {
  if (value == null) return <span className="league-value-empty">—</span>;
  return <span className={`league-value league-value--${toneOf(value)}`}>{formatSignedCompactCurrency(value)}</span>;
}
