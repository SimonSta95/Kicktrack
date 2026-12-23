import type { ColumnDef } from "@tanstack/react-table";
import { Gavel, Store } from "lucide-react";
import { PositionBadge } from "@/components/position-badge/PositionBadge";
import { WatchButton } from "@/features/watchlist/WatchButton";
import { compareNullableNumbers, pointsPerMillion } from "@/lib/numbers";
import { POSITION_CODE } from "@/lib/positions";
import { LeaguePriceIndicator } from "./LeaguePriceIndicator";
import { Decimal, ExpiryCell, MarketPlayerCell, MarketValueCell, OwnBidCell, PointsCell, PriceCell, SellerCell, SignedMoney } from "./MarketCells";
import { MarketSparkline, RecentFormBars } from "./MarketMiniCharts";
import type { MarketEntry } from "./types";
import type { MarketInsights } from "./use-market-insights";

type Options = {
  leagueId: string;
  insights: MarketInsights;
  ownPlayerIds: Set<string>;
  /** Seconds since the market list was loaded. */
  elapsedSeconds: number;
  onBid: (entry: MarketEntry) => void;
  onSell: (playerId: string) => void;
};

type NumericKey = "marketValue" | "marketValueChange24h" | "price" | "ownOffer";

export function marketColumns({ leagueId, insights, ownPlayerIds, elapsedSeconds, onBid, onSell }: Options): ColumnDef<MarketEntry>[] {
  return [
    {
      accessorKey: "name",
      header: "Spieler",
      cell: ({ row }) => <MarketPlayerCell entry={row.original} leagueId={leagueId} />,
    },
    {
      id: "position",
      accessorFn: (entry) => POSITION_CODE[entry.position],
      header: "Pos.",
      cell: ({ row }) => <PositionBadge position={row.original.position} />,
    },
    {
      id: "seller",
      accessorFn: (entry) => entry.isKickbaseSeller ? "Kickbase" : entry.sellerName ?? entry.sellerId ?? "Manager",
      header: "Anbieter",
      cell: ({ row }) => <SellerCell entry={row.original} own={ownPlayerIds.has(row.original.playerId)} />,
    },
    {
      ...numeric("marketValue", "Marktwert"),
      cell: ({ row }) => <MarketValueCell value={row.original.marketValue} fair={insights.fairValues.get(row.original.playerId)} loading={insights.loading.fairValues} />,
    },
    {
      ...numeric("marketValueChange24h", "24 Std."),
      cell: ({ row }) => <SignedMoney value={row.original.marketValueChange24h} />,
    },
    {
      id: "mvHistory",
      header: "MW-Verlauf",
      enableSorting: false,
      cell: ({ row }) => <MarketSparkline points={insights.histories?.[row.original.playerId] ?? []} prediction={insights.predictions.get(row.original.playerId)} currentValue={row.original.marketValue} />,
    },
    {
      ...numeric("price", "Preis"),
      cell: ({ row }) => <PriceCell entry={row.original} own={ownPlayerIds.has(row.original.playerId)} />,
    },
    {
      ...missingLast("leaguePrice", "Typ. Preis", (entry) => insights.prices.get(entry.playerId)?.typicalPrice),
      cell: ({ row }) => <LeaguePriceIndicator stat={insights.prices.get(row.original.playerId)} loading={insights.loading.prices} />,
    },
    {
      ...missingLast("points", "Punkte", (entry) => entry.pointsTotal),
      cell: ({ row }) => <PointsCell total={row.original.pointsTotal} average={row.original.averagePoints} />,
    },
    {
      ...missingLast("pointsPerMillion", "Pkt/Mio", (entry) => pointsPerMillion(entry.averagePoints, entry.marketValue)),
      cell: ({ row }) => <Decimal value={pointsPerMillion(row.original.averagePoints, row.original.marketValue)} />,
    },
    {
      id: "recentForm",
      header: "Form",
      enableSorting: false,
      cell: ({ row }) => <RecentFormBars entries={insights.forms?.forms[row.original.playerId]} loading={insights.loading.forms} unavailable={insights.forms?.unavailablePlayerIds.includes(row.original.playerId)} />,
    },
    {
      ...numeric("ownOffer", "Mein Gebot"),
      cell: ({ row }) => <OwnBidCell value={row.original.ownOffer} />,
    },
    {
      ...missingLast("expiresInSeconds", "Restzeit", (entry) => entry.expiresInSeconds),
      cell: ({ row }) => <ExpiryCell seconds={row.original.expiresInSeconds == null ? null : row.original.expiresInSeconds - elapsedSeconds} />,
    },
    {
      id: "actions",
      header: () => <span className="sr-only">Aktionen</span>,
      enableSorting: false,
      cell: ({ row }) => <RowActions entry={row.original} leagueId={leagueId} own={ownPlayerIds.has(row.original.playerId)} onBid={onBid} onSell={onSell} />,
    },
  ];
}

function RowActions({ entry, leagueId, own, onBid, onSell }: { entry: MarketEntry; leagueId: string; own: boolean } & Pick<Options, "onBid" | "onSell">) {
  const hasBid = entry.ownOffer != null;
  return (
    <div className="market-actions" onClick={(event) => event.stopPropagation()}>
      <WatchButton leagueId={leagueId} playerId={entry.playerId} playerName={entry.name} />
      {own ? (
        <button type="button" className="market-action-trigger is-sale" onClick={() => onSell(entry.playerId)} aria-label={`${entry.name}: Verkauf verwalten`} title="Verkauf verwalten">
          <Store size={15} /><span>Verkauf</span>
        </button>
      ) : (
        <button type="button" className={`market-action-trigger${hasBid ? " has-offer" : ""}`} onClick={() => onBid(entry)} aria-label={`${entry.name}: Gebot verwalten`} title={hasBid ? "Gebot ändern" : "Bieten"}>
          <Gavel size={15} /><span>{hasBid ? "Ändern" : "Bieten"}</span>
        </button>
      )}
    </div>
  );
}

function numeric(key: NumericKey, header: string) {
  return {
    accessorKey: key,
    header,
    sortingFn: (a, b) => compareNullableNumbers(a.original[key], b.original[key]),
  } satisfies ColumnDef<MarketEntry>;
}

/** Sorted by value, with unknown values at the end in both directions. */
function missingLast(id: string, header: string, value: (entry: MarketEntry) => number | null | undefined) {
  return {
    id,
    header,
    accessorFn: (entry) => value(entry) ?? undefined,
    sortingFn: "basic",
    sortUndefined: "last",
  } satisfies ColumnDef<MarketEntry>;
}
