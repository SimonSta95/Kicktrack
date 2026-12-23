import { toneOf } from "@/lib/format";
import type { PerformanceBreakdown, PlayerPerformanceEntry } from "./types";

export function PerformanceSection({ entries, selectedDay, onSelect }: { entries: PlayerPerformanceEntry[]; selectedDay: number | null; onSelect: (day: number) => void }) {
  // The backend already removes upcoming fixtures. We deliberately do not pad
  // this to 34 bars: only matchdays that have actually become active belong here.
  const activeMatchdays = entries.filter((entry) => entry.dayNumber > 0);
  const positiveMax = Math.max(100, ...activeMatchdays.map((entry) => Math.max(entry.points ?? 0, 0)));
  const negativeMax = Math.max(20, ...activeMatchdays.map((entry) => Math.abs(Math.min(entry.points ?? 0, 0))));

  return (
    <section className="player-section">
      <div className="player-section__heading">
        <div><span>Performance</span><strong>{activeMatchdays.length} {activeMatchdays.length === 1 ? "aktiver Spieltag" : "aktive Spieltage"}</strong></div>
        <small>Balken anklicken für Aufschlüsselung</small>
      </div>
      {activeMatchdays.length ? (
        <div className="performance-bars" role="list" aria-label="Punkte nach aktivem Spieltag">
          {activeMatchdays.map((entry) => {
            const points = entry.points ?? 0;
            const height = points >= 0
              ? Math.max(8, Math.min(100, points / positiveMax * 100))
              : Math.max(8, Math.min(42, Math.abs(points) / negativeMax * 42));
            const performanceTone = getPerformanceTone(points);
            return (
              <button
                key={entry.dayNumber}
                type="button"
                className={`performance-bar is-${performanceTone} ${selectedDay === entry.dayNumber ? "is-active" : ""}`}
                onClick={() => onSelect(entry.dayNumber)}
                title={`Spieltag ${entry.dayNumber}: ${points} Punkte`}
              >
                <span className="performance-bar__value">{points}</span>
                <span className="performance-bar__track"><span style={{ height: `${height}%` }} /></span>
                <span className="performance-bar__day">{entry.dayNumber}</span>
              </button>
            );
          })}
        </div>
      ) : <div className="player-section__empty">Noch kein Spieltag dieser Saison ist aktiv.</div>}
    </section>
  );
}

function getPerformanceTone(points: number) {
  // Kickbase-style performance bands: strong matchdays green, ordinary/low
  // positive matchdays orange, minus points red. No future/zero placeholders.
  if (points >= 100) return "great";
  if (points >= 0) return "okay";
  return "bad";
}

export function BreakdownSection({ day, data, loading, error }: { day: number; data: PerformanceBreakdown | undefined; loading: boolean; error: boolean }) {
  return (
    <section className="player-section player-breakdown">
      <div className="player-section__heading"><div><span>Spieltag {day}</span><strong>{data?.totalPoints == null ? "Punkte-Aufschlüsselung" : `${data.totalPoints} Punkte`}</strong></div></div>
      {loading ? <div className="player-section__empty">Aufschlüsselung wird geladen …</div> : error ? <div className="player-section__empty">Kickbase konnte die Aufschlüsselung nicht liefern.</div> : data?.items?.length ? (
        <div className="breakdown-list">{data.items.map((item) => <div className="breakdown-row" key={item.id}><span>{item.label}{item.count && item.count > 1 ? ` × ${item.count}` : ""}</span><strong className={`tone-${toneOf(item.points)}`}>{item.points > 0 ? "+" : ""}{item.points}</strong></div>)}</div>
      ) : <div className="player-section__empty">Für diesen Spieltag liefert Kickbase keine einzelne Punkte-Aufschlüsselung.</div>}
    </section>
  );
}
