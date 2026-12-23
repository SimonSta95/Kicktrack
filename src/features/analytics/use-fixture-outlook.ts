import { invoke } from "@tauri-apps/api/core";
import { useQuery } from "@tanstack/react-query";
import type { FixtureOutlookResponse } from "./fixture-rating";

export function useFixtureOutlook() {
  return useQuery({
    queryKey: ["analytics", "fixture-outlook"],
    queryFn: () => invoke<FixtureOutlookResponse>("fixture_outlook"),
    staleTime: 30 * 60 * 1000,
  });
}
