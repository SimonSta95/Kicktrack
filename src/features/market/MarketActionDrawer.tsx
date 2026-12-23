import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Gavel, Trash2, X, XCircle } from "lucide-react";
import { PlayerStatus } from "@/components/player-status/PlayerStatus";
import { EuroInput } from "@/components/ui/EuroInput";
import { SideDrawer } from "@/components/ui/SideDrawer";
import { useAccountQuery, useSquadQuery } from "@/hooks/use-league-data";

import { formatEuroInput, parseEuroInput } from "@/lib/euro-input";
import { formatCurrency, formatNumber } from "@/lib/format";
import { DEFAULT_SQUAD_LIMIT, formatCreditLimitLabel } from "@/lib/kickbase-rules";
import { POSITION_LABEL } from "@/lib/positions";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { marketActionError } from "./action-error";
import { placeMarketOffer, withdrawMarketOffer } from "./api";
import { bidReasonLabel, conspicuousBidExcess, evaluateBidEligibility, resolveBalanceAfterActiveBids } from "./bid-eligibility";
import type { MarketEntry } from "./types";
import "./market-drawers.css";

export function MarketActionDrawer({ entry, entries, leagueId, onClose, onChanged }: { entry: MarketEntry; entries: MarketEntry[]; leagueId: string; onClose: () => void; onChanged: () => Promise<void> }) {
  const [priceText, setPriceText] = useState(() => formatEuroInput(entry.ownOffer ?? entry.price ?? entry.marketValue));
  const [confirming, setConfirming] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const accountQuery = useAccountQuery(leagueId, { staleTime: 0 });
  const squadQuery = useSquadQuery(leagueId, { staleTime: 0 });
  const logo = getBundledTeamLogo(entry.teamId);
  const price = parseEuroInput(priceText);
  const squadValue = (squadQuery.data?.players ?? []).reduce((sum, player) => sum + Math.max(0, player.marketValue ?? 0), 0);
  const visibleActiveBidTotal = entries.reduce((sum, marketEntry) => sum + Math.max(0, marketEntry.ownOffer ?? 0), 0);
  const balanceAfterActiveBids = resolveBalanceAfterActiveBids(
    accountQuery.data?.budget ?? null,
    accountQuery.data?.budgetAfterActiveBids ?? null,
    visibleActiveBidTotal,
  );
  const squadLimit = accountQuery.data?.squadLimit ?? DEFAULT_SQUAD_LIMIT;
  const eligibility = evaluateBidEligibility({
    bid: price,
    marketValue: entry.marketValue,
    squadValue,
    balanceAfterActiveBids,
    existingBid: entry.ownOffer,
    squadSize: accountQuery.data?.squadSize ?? squadQuery.data?.players.length ?? null,
    squadLimit,
  });

  const offerMutation = useMutation({
    mutationFn: async () => {
      const [freshAccount, freshSquad] = await Promise.all([accountQuery.refetch(), squadQuery.refetch()]);
      const freshSquadValue = (freshSquad.data?.players ?? []).reduce((sum, player) => sum + Math.max(0, player.marketValue ?? 0), 0);
      const freshBalanceAfterActiveBids = resolveBalanceAfterActiveBids(
        freshAccount.data?.budget ?? null,
        freshAccount.data?.budgetAfterActiveBids ?? null,
        visibleActiveBidTotal,
      );
      const freshEligibility = evaluateBidEligibility({
        bid: price,
        marketValue: entry.marketValue,
        squadValue: freshSquadValue,
        balanceAfterActiveBids: freshBalanceAfterActiveBids,
        existingBid: entry.ownOffer,
        squadSize: freshAccount.data?.squadSize ?? freshSquad.data?.players.length ?? null,
        squadLimit: freshAccount.data?.squadLimit ?? DEFAULT_SQUAD_LIMIT,
      });
      if (!freshEligibility.allowed) {
        throw new Error(freshEligibility.reasons.map(bidReasonLabel).join(" "));
      }
      return placeMarketOffer(leagueId, entry.playerId, price!);
    },
    onSuccess: async () => { setConfirming(false); setMessage(entry.ownOffer != null ? "Gebot aktualisiert." : "Gebot abgegeben."); await onChanged(); window.setTimeout(onClose, 550); },
    onError: (error) => setMessage(marketActionError(error)),
  });
  const withdrawMutation = useMutation({
    mutationFn: () => withdrawMarketOffer(leagueId, entry.playerId, entry.ownOfferId!),
    onSuccess: async () => { setMessage("Gebot zurückgezogen."); await onChanged(); window.setTimeout(onClose, 550); },
    onError: (error) => setMessage(marketActionError(error)),
  });
  const canWithdraw = entry.ownOffer != null && Boolean(entry.ownOfferId);
  const busy = offerMutation.isPending || withdrawMutation.isPending;
  const validPrice = price != null && price > 0;
  const excess = conspicuousBidExcess(price, entry.marketValue, entry.price);
  const canSubmit = validPrice && eligibility.allowed && !accountQuery.isFetching && !squadQuery.isFetching;

  const changePrice = (value: string) => { setPriceText(value); setMessage(null); setConfirming(false); };
  const submit = () => {
    // The question is answered with its own button, so a second Enter cannot skip it.
    if (!canSubmit || busy || confirming) return;
    if (excess != null) setConfirming(true);
    else offerMutation.mutate();
  };

  return <SideDrawer label={`Gebot für ${entry.name}`} className="market-action-drawer" onClose={onClose}>
      <header className="market-action-drawer__header">
        <div className="market-action-player">
          <span className="market-action-player__portrait">{entry.portraitDataUrl ? <img src={entry.portraitDataUrl} alt=""/> : entry.name.slice(0,1)}</span>
          <div><div className="market-action-player__name">{logo?<img src={logo} alt="" aria-hidden/>:null}<strong>{entry.name}</strong><PlayerStatus status={entry.status} statusList={entry.statusList} statusText={entry.statusText} compact={false} playerId={entry.playerId} leagueId={leagueId}/></div><span>{POSITION_LABEL[entry.position]} · {entry.isKickbaseSeller ? "Kickbase" : entry.sellerName ?? "Manager"}</span></div>
        </div>
        <button type="button" className="market-action-close" onClick={onClose} aria-label="Schließen"><X size={19}/></button>
      </header>

      <div className="market-action-stats">
        <ActionStat label="Marktwert" value={formatCurrency(entry.marketValue)} />
        <ActionStat label="Preis" value={formatCurrency(entry.price)} />
        <ActionStat label="Verfügbar" value={formatCurrency(accountQuery.data?.budget)} />
        <ActionStat label="Nach Geboten" value={formatCurrency(balanceAfterActiveBids)} />
      </div>

      <form className="market-bid-form" onSubmit={(event) => { event.preventDefault(); submit(); }}>
        <label htmlFor="market-bid-price">{entry.ownOffer != null ? "Gebot ändern" : "Gebot abgeben"}</label>
        <div className="market-bid-input"><EuroInput id="market-bid-price" value={priceText} onValueChange={changePrice} readOnly={busy} autoFocus/><span>€</span></div>
        <div className="market-bid-shortcuts">
          {[entry.marketValue, entry.price].filter((value, index, arr): value is number => value != null && arr.indexOf(value)===index).map((value)=><button key={value} type="button" disabled={busy} onClick={()=>changePrice(formatEuroInput(value))}>{value===entry.marketValue?"Marktwert":"Preis"} · {formatCurrency(value)}</button>)}
        </div>
        {entry.ownOffer != null ? <p className="market-current-bid">Aktuelles Gebot: <strong>{formatCurrency(entry.ownOffer)}</strong></p> : null}
        <div className="market-bid-eligibility" aria-live="polite">
          <EligibilityLine status={eligibility.squadSlotsFree == null || eligibility.squadSlotsFree > 0 ? "ok" : "blocked"} label={eligibility.squadSlotsFree == null ? "Kaderplätze werden geprüft" : eligibility.squadSlotsFree > 0 ? `${eligibility.squadSlotsFree} ${eligibility.squadSlotsFree === 1 ? "Kaderplatz" : "Kaderplätze"} frei` : `Kader voll · ${squadLimit} / ${squadLimit}`} />
          <EligibilityLine status={eligibility.maximumBid == null ? "warning" : price == null || price <= eligibility.maximumBid ? "ok" : "blocked"} label={eligibility.maximumBid == null ? "Budgetgrenze derzeit nicht verfügbar" : `${formatCreditLimitLabel()} · max. ${formatCurrency(eligibility.maximumBid)}`} />
          {eligibility.minimumBid != null ? <EligibilityLine status={price == null || price >= eligibility.minimumBid ? "ok" : "blocked"} label={`Mindestens Marktwert · ${formatCurrency(eligibility.minimumBid)}`} /> : null}
        </div>
        {!validPrice && priceText.trim() ? <p className="market-bid-blocker" role="alert">Bitte einen ganzen Euro-Betrag eingeben, zum Beispiel 1.500.000.</p> : null}
        {!eligibility.allowed && validPrice ? <p className="market-bid-blocker">{eligibility.reasons.map(bidReasonLabel).join(" ")}</p> : null}
        {message ? <p className={`market-action-message${offerMutation.isError||withdrawMutation.isError?" is-error":""}`}>{message}</p> : null}
        {confirming ? (
          <div className="market-bid-confirm" role="alertdialog" aria-labelledby="market-bid-confirm-text">
            <p id="market-bid-confirm-text"><AlertTriangle size={16} aria-hidden/><span>Dein Gebot von <strong>{formatCurrency(price)}</strong> liegt {formatNumber((excess ?? 0) * 100)} % über {(entry.price ?? 0) > (entry.marketValue ?? 0) ? "dem Preis" : "dem Marktwert"}. Wirklich so viel bieten?</span></p>
            <div>
              <button type="button" disabled={busy} onClick={()=>setConfirming(false)}>Abbrechen</button>
              <button type="button" className="market-primary-button" disabled={!canSubmit||busy} onClick={()=>offerMutation.mutate()}>{offerMutation.isPending?"Wird gesendet …":"Ja, bieten"}</button>
            </div>
          </div>
        ) : null}
        <div className={`market-bid-actions${canWithdraw ? " has-two" : ""}`}>
          {canWithdraw ? <button type="button" className="market-withdraw-button" disabled={busy} onClick={()=>withdrawMutation.mutate()}><Trash2 size={16}/> Zurückziehen</button> : null}
          <button type="submit" className="market-primary-button" disabled={!canSubmit||busy||confirming}><Gavel size={16}/>{offerMutation.isPending?"Wird gesendet …":entry.ownOffer!=null?"Gebot aktualisieren":"Gebot abgeben"}</button>
        </div>
      </form>
  </SideDrawer>;
}

function EligibilityLine({ status, label }: { status: "ok" | "blocked" | "warning"; label: string }) {
  const ok = status === "ok";
  return <div className={`market-bid-eligibility__line is-${status}`}>{ok ? <CheckCircle2 size={14}/> : <XCircle size={14}/>}<span>{label}</span></div>;
}

function ActionStat({ label, value }: { label: string; value: string }) {
  return <div><span>{label}</span><strong>{value}</strong></div>;
}
