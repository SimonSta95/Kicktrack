import type { FairValueEstimate } from "@/features/fair-value/types";
import { PlayerStatus } from "@/components/player-status/PlayerStatus";
import { formatCurrency, formatDuration, formatMillions, formatNumber, formatSignedCurrency, toneOf } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import type { MarketEntry } from "./types";

const SOON_SECONDS = 3600;

export function MarketPlayerCell({ entry, leagueId }: { entry: MarketEntry; leagueId: string }) {
  const logo = getBundledTeamLogo(entry.teamId);
  return (
    <div className="market-player">
      <span className="market-player__portrait">{entry.portraitDataUrl ? <img src={entry.portraitDataUrl} alt="" /> : entry.name.slice(0, 1).toUpperCase()}</span>
      {logo ? <img className="market-player__team" src={logo} alt="" aria-hidden /> : null}
      <span className="market-player__name-block">
        {entry.firstName || entry.isNew ? (
          <span className="market-player__above">
            {entry.isNew ? <span className="market-player__new">NEU</span> : null}
            {entry.firstName ? <span className="market-player__first-name">{entry.firstName}</span> : null}
          </span>
        ) : null}
        <strong title={entry.name}>{entry.name}</strong>
      </span>
      <PlayerStatus status={entry.status} statusList={entry.statusList} statusText={entry.statusText} playerId={entry.playerId} leagueId={leagueId} />
    </div>
  );
}

export function SellerCell({ entry, own }: { entry: MarketEntry; own: boolean }) {
  const kind = own ? " market-seller--self" : entry.isKickbaseSeller ? " market-seller--kickbase" : "";
  return <span className={`market-seller${kind}`}>{sellerName(entry, own)}</span>;
}

function sellerName(entry: MarketEntry, own: boolean) {
  return own ? "Du" : entry.isKickbaseSeller ? "Kickbase" : entry.sellerName ?? "Manager";
}

export function MarketValueCell({ value, fair, loading }: { value: number | null; fair: FairValueEstimate | null | undefined; loading: boolean }) {
  if (!fair) return <span className="market-value-cell"><Money value={value} />{loading ? <small>Fair …</small> : null}</span>;
  const percent = Math.round(Math.abs(fair.gap) * 100);
  const direction = fair.gap < 0 ? "unter" : "über";
  const description = `Marktwert liegt ${percent} % ${direction} dem Fair Value von ${formatMillions(fair.fairValue)}${fair.reliable ? "" : " (wenige Einsätze, daher unsicher)"}`;
  return (
    <span className="market-value-cell" title={description}>
      <Money value={value} />
      <small className={fair.reliable ? `is-${fair.rating}` : undefined}>
        {fair.reliable ? "" : "~"}{percent} % {direction} Fair
      </small>
    </span>
  );
}

export function PointsCell({ total, average }: { total: number | null; average: number | null }) {
  if (total == null && average == null) return <NoValue />;
  return <span className="market-points-cell"><strong>{formatNumber(total)}</strong><small>Ø {formatNumber(average, 1)}</small></span>;
}

export function ExpiryCell({ seconds }: { seconds: number | null }) {
  if (seconds == null) return <NoValue />;
  const remaining = Math.max(seconds, 0);
  return <span className={`market-expiry${remaining <= SOON_SECONDS ? " is-soon" : ""}`}>{formatDuration(remaining)}</span>;
}

/** Asking price. Narrow windows show seller and own bid below it instead of in their own columns. */
export function PriceCell({ entry, own }: { entry: MarketEntry; own: boolean }) {
  return (
    <span className={`market-value-cell${entry.ownOffer == null ? "" : " has-bid"}`}>
      <Money value={entry.price} />
      <small className="market-price-seller">{sellerName(entry, own)}</small>
      {entry.ownOffer == null ? null : <small className="market-price-bid">{formatCurrency(entry.ownOffer)}</small>}
    </span>
  );
}

export function OwnBidCell({ value }: { value: number | null }) {
  return value == null ? <NoValue /> : <span className="market-own-offer">{formatCurrency(value)}</span>;
}

export function Money({ value }: { value: number | null }) {
  return value == null ? <NoValue /> : <span className="market-value">{formatCurrency(value)}</span>;
}

export function SignedMoney({ value }: { value: number | null }) {
  return value == null ? <NoValue /> : <span className={`market-value is-${toneOf(value)}`}>{formatSignedCurrency(value)}</span>;
}

export function Decimal({ value }: { value: number | null }) {
  return value == null ? <NoValue /> : <span className="market-value">{formatNumber(value, 1)}</span>;
}

function NoValue() {
  return <span className="market-empty">—</span>;
}
