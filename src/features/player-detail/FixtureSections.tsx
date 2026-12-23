import { MapPin } from "lucide-react";
import { formatKickoff, formatNumber } from "@/lib/format";
import { getBundledTeamLogo } from "@/lib/team-assets";
import { rateFixture, type FixtureOutlookItem } from "../analytics/fixture-rating";
import type { NextFixture } from "../squad/types";

export function NextFixtureCard({ fixture, teamId, dayNumber, loading }: { fixture: NextFixture | null; teamId: string | null; dayNumber: number | null; loading: boolean }) {
  if (loading) return <section className="player-next-fixture is-loading"><MapPin size={15}/><span>Nächster Gegner wird geladen …</span></section>;
  if (!fixture || !teamId) return null;
  const isHome = fixture.homeTeamId === teamId;
  const opponentId = isHome ? fixture.awayTeamId : fixture.homeTeamId;
  const opponent = isHome ? fixture.awayTeamName : fixture.homeTeamName;
  const opponentLogo = getBundledTeamLogo(opponentId);
  return <section className="player-next-fixture">
    <div><span>{dayNumber == null ? "Nächster Spieltag" : `Spieltag ${dayNumber}`}</span><strong>{isHome ? "Heimspiel" : "Auswärtsspiel"}</strong></div>
    <div className="player-next-fixture__opponent">{opponentLogo ? <img src={opponentLogo} alt="" aria-hidden/> : null}<strong>{isHome ? "vs." : "@"} {opponent}</strong>{fixture.kickoff ? <small>{formatKickoff(fixture.kickoff)}</small> : null}</div>
  </section>;
}

export function FixtureOutlookSection({ items, position, quality, completedMatches, loading }: { items: FixtureOutlookItem[]; position: number | null; quality: "LOW" | "MEDIUM" | "HIGH" | null; completedMatches: number; loading: boolean }) {
  if (loading) return null;
  if (!items.length) return null;
  const rated = items.map((item) => rateFixture(item, position));
  const average = rated.reduce((sum, item) => sum + item.favorability, 0) / rated.length;
  const qualityLabel = quality === "HIGH" ? "hohe Datenbasis" : quality === "MEDIUM" ? "mittlere Datenbasis" : "frühe Saison · geringe Datenbasis";
  return <section className="player-section fixture-outlook">
    <div className="player-section__heading"><div><span>Restprogramm</span><strong>{formatNumber(average, 1)} / 10</strong></div><small>{qualityLabel} · {completedMatches} Spiele</small></div>
    <div className="fixture-outlook__list">{rated.map((item) => {
      const logo = getBundledTeamLogo(item.opponentId);
      const toneClass = item.favorability >= 6.2 ? "is-good" : item.favorability < 4.5 ? "is-hard" : "is-neutral";
      return <div className={`fixture-outlook__item ${toneClass}`} key={`${item.dayNumber}-${item.matchId}-${item.opponentId}`}>
        <span className="fixture-outlook__day">ST {item.dayNumber}</span>
        <div>{logo ? <img src={logo} alt="" aria-hidden /> : null}<strong>{item.isHome ? "vs." : "@"} {item.opponentName}</strong></div>
        <span className="fixture-outlook__rating">{formatNumber(item.favorability, 1)} <small>{item.label}</small></span>
      </div>;
    })}</div>
    <p className="fixture-outlook__hint">Die Bewertung hängt von der Position ab: Für TW und ABW zählt die Offensive des Gegners, für ST seine Defensive, für MF beides. Heimspiele zählen etwas mehr.</p>
  </section>;
}
