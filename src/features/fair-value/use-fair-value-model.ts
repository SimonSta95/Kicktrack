import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { getFairValueDataset } from "./api";
import { buildFairValueModel } from "./fair-value-model";

/** The league's fair-value model. All pages share one dataset request and one model. */
export function useFairValueModel(leagueId: string) {
  const query = useQuery({
    queryKey: ["fair-value", "dataset", leagueId],
    queryFn: () => getFairValueDataset(leagueId),
    staleTime: 10 * 60 * 1000,
  });
  const model = useMemo(() => buildFairValueModel(query.data?.players ?? []), [query.data?.players]);
  return { query, model };
}
