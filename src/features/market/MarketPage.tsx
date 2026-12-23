import { useEffect, useMemo, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { type SortingState, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import { BarChart3, Calculator, Flame, Gavel, Search, ShoppingBag, Sparkles, Star, Store, TimerReset, WalletCards } from "lucide-react";
import { DataTable } from "@/components/ui/DataTable";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageHeader } from "@/components/ui/PageHeader";
import { SegmentedFilter, type FilterOption } from "@/components/ui/SegmentedFilter";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import type { PlayerPosition } from "@/features/squad/types";
import { useWatchedPlayerIds } from "@/features/watchlist/use-watchlist";
import { useAccountQuery, useSquadQuery } from "@/hooks/use-league-data";
import { formatCurrency, toneOf } from "@/lib/format";
import { POSITION_FILTERS } from "@/lib/positions";
import { resolveBalanceAfterActiveBids } from "./bid-eligibility";
import { BudgetPlannerDrawer } from "./BudgetPlannerDrawer";
import { marketColumns } from "./market-columns";
import { isEfficient, isRising } from "./market-signals";
import { MarketActionDrawer } from "./MarketActionDrawer";
import { MarketSalesDrawer } from "./MarketSalesDrawer";
import { TradingAnalysisDrawer } from "./TradingAnalysisDrawer";
import type { MarketEntry } from "./types";
import { useMarketInsights } from "./use-market-insights";
import "./market.css";
import "./market-table.css";

type Signal = "ALL" | "HOT" | "VALUE" | "BIDS" | "WATCHED";
type OpenDrawer =
  | { kind: "bid"; entry: MarketEntry }
  | { kind: "sales"; playerId: string | null }
  | { kind: "budget" }
  | { kind: "trading" };

const SIGNAL_FILTERS: FilterOption<Signal>[] = [
  { value: "ALL", label: "Alle Angebote" },
  { value: "HOT", label: "Steigend", icon: <Flame size={13} />, title: "Marktwert steigt stabil oder beschleunigt oder dreht gerade nach oben" },
  { value: "VALUE", label: "Effizient", icon: <Sparkles size={13} />, title: "Mindestens 70 Ø Punkte und 8,0 Punkte pro Mio." },
  { value: "BIDS", label: "Meine Gebote", icon: <Gavel size={13} /> },
  { value: "WATCHED", label: "Merkliste", icon: <Star size={13} /> },
];

export function MarketPage({ entries: listed, leagueId }: { entries: MarketEntry[]; leagueId: string }) {
  const { openPlayerDetail } = usePlayerDetail();
  const queryClient = useQueryClient();
  const [sorting, setSorting] = useState<SortingState>([{ id: "expiresInSeconds", desc: false }]);
  const [query, setQuery] = useState("");
  const [position, setPosition] = useState<"ALL" | PlayerPosition>("ALL");
  const [signal, setSignal] = useState<Signal>("ALL");
  const [drawer, setDrawer] = useState<OpenDrawer | null>(null);
  const { data: squad } = useSquadQuery(leagueId);
  const { data: account } = useAccountQuery(leagueId);
  const ownPlayerIds = useMemo(() => new Set((squad?.players ?? []).map((player) => player.id)), [squad]);
  const watchedIds = useWatchedPlayerIds(leagueId);
  const insights = useMarketInsights(leagueId, listed);
  const { entries, dynamics } = insights;
  const elapsedSeconds = useElapsedSeconds(leagueId, listed);

  const matchesSignal = useMemo<Record<Signal, (entry: MarketEntry) => boolean>>(() => ({
    ALL: () => true,
    HOT: (entry) => isRising(dynamics.get(entry.playerId)),
    VALUE: isEfficient,
    BIDS: (entry) => entry.ownOffer != null,
    WATCHED: (entry) => watchedIds.has(entry.playerId),
  }), [dynamics, watchedIds]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase("de-DE");
    return entries.filter((entry) =>
      (position === "ALL" || entry.position === position)
      && (!needle || `${entry.firstName ?? ""} ${entry.name} ${entry.sellerName ?? ""}`.toLocaleLowerCase("de-DE").includes(needle))
      && matchesSignal[signal](entry));
  }, [entries, matchesSignal, position, query, signal]);

  const columns = useMemo(() => marketColumns({
    leagueId,
    insights,
    ownPlayerIds,
    elapsedSeconds,
    onBid: (entry) => setDrawer({ kind: "bid", entry }),
    onSell: (playerId) => setDrawer({ kind: "sales", playerId }),
  }), [elapsedSeconds, insights, leagueId, ownPlayerIds]);

  const table = useReactTable({ data: filtered, columns, state: { sorting }, onSortingChange: setSorting, getCoreRowModel: getCoreRowModel(), getSortedRowModel: getSortedRowModel() });

  const activeBids = entries.filter(matchesSignal.BIDS).length;
  const endingSoon = entries.filter((entry) => entry.expiresInSeconds != null && entry.expiresInSeconds - elapsedSeconds <= 3600).length;
  const ownListings = entries.filter((entry) => ownPlayerIds.has(entry.playerId)).length;
  const balanceAfterBids = resolveBalanceAfterActiveBids(
    account?.budget ?? null,
    account?.budgetAfterActiveBids ?? null,
    entries.reduce((sum, entry) => sum + Math.max(0, entry.ownOffer ?? 0), 0),
  );

  const closeDrawer = () => setDrawer(null);
  const refreshMarket = async () => {
    await queryClient.invalidateQueries({ queryKey: ["market", leagueId] });
    await queryClient.invalidateQueries({ queryKey: ["account", "league", leagueId] });
  };

  return (
    <section className="market-page">
      <PageHeader title="Markt" subtitle="Transfermarkt deiner Liga.">
        <button type="button" className="page-button" onClick={() => setDrawer({ kind: "budget" })}><Calculator size={16} />Budgetplaner</button>
        <button type="button" className="page-button" onClick={() => setDrawer({ kind: "trading" })}><BarChart3 size={16} />Handelsbilanz</button>
        <button type="button" className="page-button" onClick={() => setDrawer({ kind: "sales", playerId: null })}>
          <Store size={16} />Meine Verkäufe{ownPlayerIds.size ? <strong className="market-listing-count">{ownListings}</strong> : null}
        </button>
      </PageHeader>

      <MetricStrip>
        <Metric icon={<ShoppingBag />} label="Auf dem Markt" value={`${entries.length} Spieler`} />
        <Metric icon={<WalletCards />} label="Nach Geboten" value={formatCurrency(balanceAfterBids)} tone={toneOf(balanceAfterBids)} />
        <Metric icon={<TimerReset />} label="Aktiv" value={`${activeBids} ${activeBids === 1 ? "Gebot" : "Gebote"}`} hint={endingSoon ? `${endingSoon} ${endingSoon === 1 ? "Angebot endet" : "Angebote enden"} in unter 1 Std.` : undefined} />
      </MetricStrip>

      <div className="market-toolbar">
        <SegmentedFilter label="Nach Position filtern" options={POSITION_FILTERS} value={position} onChange={setPosition} />
        <SegmentedFilter
          label="Marktsignale filtern"
          options={SIGNAL_FILTERS.map((option) => option.value === "ALL" ? option : { ...option, count: entries.filter(matchesSignal[option.value]).length })}
          value={signal}
          onChange={setSignal}
        />
        <label className="market-search"><Search size={16} /><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Spieler oder Anbieter suchen …" aria-label="Markt durchsuchen" /></label>
      </div>

      <div className="market-table-frame">
        <DataTable
          table={table}
          className="market-table"
          rowClassName={() => "market-row"}
          rowLabel={(entry) => `${entry.name} öffnen`}
          onRowClick={(entry) => openPlayerDetail({ playerId: entry.playerId, leagueId, context: { source: "market", label: "Transfermarkt" } })}
        />
        {filtered.length === 0 ? <div className="market-table-empty">Keine Spieler für diesen Filter.</div> : null}
      </div>

      {drawer?.kind === "bid" ? <MarketActionDrawer entry={drawer.entry} entries={entries} leagueId={leagueId} onClose={closeDrawer} onChanged={refreshMarket} /> : null}
      {drawer?.kind === "sales" ? <MarketSalesDrawer entries={entries} leagueId={leagueId} initialPlayerId={drawer.playerId} onClose={closeDrawer} onChanged={refreshMarket} /> : null}
      {drawer?.kind === "budget" ? <BudgetPlannerDrawer entries={entries} squadPlayers={squad?.players ?? []} leagueId={leagueId} onClose={closeDrawer} /> : null}
      {drawer?.kind === "trading" ? <TradingAnalysisDrawer leagueId={leagueId} onClose={closeDrawer} /> : null}
    </section>
  );
}

/** Seconds since Kickbase delivered this market list, updated twice a minute. */
function useElapsedSeconds(leagueId: string, listed: MarketEntry[]) {
  const queryClient = useQueryClient();
  const loadedAt = useMemo(() => queryClient.getQueryState(["market", leagueId])?.dataUpdatedAt || Date.now(), [leagueId, listed, queryClient]);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, [loadedAt]);

  return Math.max(0, Math.floor((now - loadedAt) / 1000));
}
