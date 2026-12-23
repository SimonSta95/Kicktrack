import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { useMarketDynamics } from "@/features/analytics/use-market-dynamics";
import { useMvPredictions } from "@/features/analytics/use-mv-predictions";
import { useMarketValueHistories, useRecentForms } from "@/features/analytics/use-player-histories";
import { estimateFairValue } from "@/features/fair-value/fair-value-model";
import { useFairValueModel } from "@/features/fair-value/use-fair-value-model";
import { POSITION_CODE } from "@/lib/positions";
import { getLeaguePurchasePriceStats } from "./league-price-api";
import { withDailyChange } from "./market-signals";
import type { MarketEntry } from "./types";

/** Everything the market table shows beyond Kickbase's own market list. */
export function useMarketInsights(leagueId: string, listed: MarketEntry[]) {
  const playerIds = useMemo(() => listed.map((entry) => entry.playerId), [listed]);
  const { data: histories } = useMarketValueHistories(leagueId, playerIds);
  const { data: forms, isLoading: formsLoading } = useRecentForms(leagueId, playerIds);
  const entries = useMemo(
    () => listed.map((entry) => withDailyChange(entry, histories?.[entry.playerId] ?? [])),
    [histories, listed],
  );

  const { query: fairValueQuery, model } = useFairValueModel(leagueId);
  const fairValues = useMemo(() => new Map(entries.map((entry) => [entry.playerId, estimateFairValue(model, {
    position: POSITION_CODE[entry.position],
    marketValue: entry.marketValue,
    averagePoints: entry.averagePoints,
    totalPoints: entry.pointsTotal,
  })])), [entries, model]);

  const marketValues = useMemo(() => entries.map(({ playerId, marketValue, marketValueChange24h }) => ({ playerId, marketValue, marketValueChange24h })), [entries]);
  const dynamics = useMarketDynamics(leagueId, marketValues);
  const { byPlayer: predictions } = useMvPredictions(leagueId, marketValues);

  const priceInputs = useMemo(() => entries.map(({ playerId, marketValue }) => ({ playerId, marketValue })), [entries]);
  const pricesQuery = useQuery({
    queryKey: ["analytics", "league-purchase-prices", leagueId, priceInputs],
    queryFn: () => getLeaguePurchasePriceStats(leagueId, priceInputs),
    enabled: leagueId.length > 0 && priceInputs.length > 0,
    staleTime: 5 * 60 * 1000,
  });
  const prices = useMemo(() => new Map((pricesQuery.data ?? []).map((stat) => [stat.playerId, stat])), [pricesQuery.data]);

  const loading = { forms: formsLoading, fairValues: fairValueQuery.isLoading, prices: pricesQuery.isLoading };
  return useMemo(
    () => ({ entries, histories, forms, fairValues, dynamics, predictions, prices, loading }),
    [entries, histories, forms, fairValues, dynamics, predictions, prices, loading.forms, loading.fairValues, loading.prices],
  );
}

export type MarketInsights = ReturnType<typeof useMarketInsights>;
