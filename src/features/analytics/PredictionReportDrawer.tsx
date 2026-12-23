import { useQuery } from "@tanstack/react-query";
import { Check, X } from "lucide-react";
import { Metric, MetricStrip } from "@/components/ui/MetricStrip";
import { PageState } from "@/components/ui/PageState";
import { SideDrawer } from "@/components/ui/SideDrawer";
import { usePlayerDetail } from "@/features/player-detail/PlayerDetailProvider";
import { formatCompactCurrency, formatNumber, formatRate, formatShortDate, formatSignedCurrency, toneOf } from "@/lib/format";
import { getPredictionReport, summarizePredictions } from "./prediction-report";
import "./prediction-report.css";

export function usePredictionReport(leagueId: string) {
  return useQuery({
    queryKey: ["prediction-report", leagueId],
    queryFn: () => getPredictionReport(leagueId),
    staleTime: 5 * 60_000,
  });
}

/** Compares the stored 22:00 forecasts with the market values that followed. */
export function PredictionReportDrawer({ leagueId, onClose }: { leagueId: string; onClose: () => void }) {
  const { openPlayerDetail } = usePlayerDetail();
  const query = usePredictionReport(leagueId);
  const days = query.data?.days ?? [];
  const latest = query.data?.latest ?? [];
  const summary = summarizePredictions(days);

  return (
    <SideDrawer label="Prognose-Bilanz" className="prediction-report" onClose={onClose}>
      <header className="prediction-report__header">
        <div>
          <h2>PROGNOSE-BILANZ</h2>
          <p>Was KickTrack für 22 Uhr vorhergesagt hat und was danach wirklich passiert ist.</p>
        </div>
        <button type="button" className="drawer-close" onClick={onClose} aria-label="Schließen"><X size={19} /></button>
      </header>

      {query.isLoading ? <PageState kind="loading" title="Prognosen werden ausgewertet …" />
        : query.isError ? <PageState kind="error" title="Die Prognose-Bilanz konnte nicht geladen werden." retry={() => query.refetch()} />
          : !summary ? <PageState kind="empty" title="Noch keine ausgewertete Prognose">Öffne KickTrack vor und nach 22 Uhr. Danach steht hier, wie gut die Vorhersage war.</PageState>
            : (
              <div className="prediction-report__body">
                <MetricStrip>
                  <Metric label="Richtung richtig" value={formatRate(summary.hitRate)} hint={`${formatNumber(summary.playerCount)} Prognosen`} />
                  <Metric label="Ø daneben" value={formatCompactCurrency(summary.meanError)} hint="pro Spieler" />
                  <Metric label="Gegenüber Vortag" value={baselineLabel(summary.versusBaseline)} hint="als einfache Schätzung" />
                </MetricStrip>
                <p className="prediction-report__note">Zum Vergleich dient eine einfache Schätzung: Der Marktwert ändert sich genauso wie am Vortag. Nur wenn die Prognose genauer ist, bringt sie dir etwas.</p>

                <h3>Letzte {days.length === 1 ? "Auswertung" : `${days.length} Tage mit Prognosen`}</h3>
                <table>
                  <thead><tr><th scope="col">Tag</th><th scope="col">Richtung richtig</th><th scope="col" className="is-number">Ø daneben</th></tr></thead>
                  <tbody>
                    {days.map((day) => (
                      <tr key={day.date}>
                        <td>{formatShortDate(day.date)}</td>
                        <td>
                          <span className="prediction-report__rate">
                            <i aria-hidden><b style={{ width: `${day.directionHits / day.playerCount * 100}%` }} /></i>
                            {day.directionHits} von {day.playerCount}
                          </span>
                        </td>
                        <td className="is-number">{formatCompactCurrency(day.meanError)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>

                <h3>Spieler vom {formatShortDate(days[0].date)}</h3>
                <table>
                  <thead><tr><th scope="col">Spieler</th><th scope="col" className="is-number">Vorhergesagt</th><th scope="col" className="is-number">Eingetreten</th><th scope="col">Richtung</th></tr></thead>
                  <tbody>
                    {latest.map((row) => (
                      <tr key={row.playerId}>
                        <td><button type="button" onClick={() => openPlayerDetail({ playerId: row.playerId, leagueId, context: { source: "other", label: "Prognose-Bilanz" } })}>{row.name}</button></td>
                        <td className="is-number">{formatSignedCurrency(row.predictedDelta)}</td>
                        <td className={`is-number is-${toneOf(row.actualDelta)}`}>{formatSignedCurrency(row.actualDelta)}</td>
                        <td>{row.directionHit
                          ? <span className="prediction-report__hit"><Check size={15} aria-hidden />richtig</span>
                          : <span className="prediction-report__miss"><X size={15} aria-hidden />falsch</span>}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
    </SideDrawer>
  );
}

function baselineLabel(versusBaseline: number | null) {
  if (versusBaseline == null) return "—";
  const percent = Math.round(Math.abs(versusBaseline) * 100);
  if (percent === 0) return "gleich gut";
  return `${percent} % ${versusBaseline < 0 ? "genauer" : "ungenauer"}`;
}
