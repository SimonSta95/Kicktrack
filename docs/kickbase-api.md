# Kickbase API v4: Referenz für KickTrack

Diese Referenz beschreibt den Teil der Kickbase-API, den KickTrack verwendet: Endpunkte, Parameter, Antwortfelder und die Regeln, die unser Client dabei einhält.

> **Inoffizielle Schnittstelle.** Kickbase veröffentlicht für diese API keine Dokumentation und keine Stabilitätszusage. Endpunkte und Felder können sich jederzeit ändern. Diese Seite steht in keiner Verbindung zu Kickbase.

Stand: KickTrack 0.8.33, Dezember 2026. Quelle ist der Code unter `src-tauri/src`. Für diese Seite wurden keine Anfragen an die Live-API gestellt.

## Inhalt

1. [Belegstufen](#belegstufen)
2. [Grundlagen](#grundlagen)
3. [Endpunkte im Überblick](#endpunkte-im-überblick)
4. [Anmeldung und Konto](#anmeldung-und-konto)
5. [Liga und Manager](#liga-und-manager)
6. [Kader und Aufstellung](#kader-und-aufstellung)
7. [Transfermarkt lesen](#transfermarkt-lesen)
8. [Transfermarkt schreiben](#transfermarkt-schreiben)
9. [Spieler](#spieler)
10. [Wettbewerb und Live-Daten](#wettbewerb-und-live-daten)
11. [Codes und Aufzählungen](#codes-und-aufzählungen)
12. [Zeit und Marktwerte](#zeit-und-marktwerte)
13. [Regeln für Änderungen am Client](#regeln-für-änderungen-am-client)
14. [Offene Punkte](#offene-punkte)

## Belegstufen

| Stufe | Bedeutung |
|---|---|
| **Belegt** | Durch lokal gespeicherte API-Daten gestützt oder im Code ausdrücklich als beobachtetes Verhalten festgehalten. |
| **Genutzt** | KickTrack sendet oder liest es so. Die genaue Antwortform ist nicht unabhängig geprüft. |
| **Abgeleitet** | Bedeutung aus Feldname oder Verwendung erschlossen. Vor neuer Nutzung prüfen. |

Ohne Angabe gilt **Genutzt**.

Kickbase kürzt Feldnamen stark ab. Unsere Parser akzeptieren deshalb oft mehrere Namen für denselben Wert, zum Beispiel `mv` und `marketValue`. Die Tabellen nennen den zuerst geprüften Namen. Weitere akzeptierte Namen sind Absicherung und kein Beleg, dass Kickbase sie sendet.

## Grundlagen

| Thema | Wert |
|---|---|
| Basis-URL | `https://api.kickbase.com` |
| Version | Pfadpräfix `/v4` |
| Format | JSON |
| Verbindungs-Timeout | 10 Sekunden |
| Gesamt-Timeout | 20 Sekunden |

### Header

| Header | Wert | Wann |
|---|---|---|
| `Accept` | `application/json` | alle JSON-Anfragen |
| `Accept-Language` | `de-DE,de;q=0.9,en;q=0.5` | immer |
| `User-Agent` | `KickTrack/<Version>` | immer |
| `Authorization` | `Bearer <token>` | alles außer Login |
| `Cookie` | `kkstrauth=<token>` | alles außer Login |

KickTrack sendet das Token immer als Bearer-Header und als Cookie. Ob einer der beiden Wege genügt, ist nicht geprüft.

### Platzhalter

| Platzhalter | Bedeutung |
|---|---|
| `{leagueId}` | Liga-ID aus `/v4/leagues/selection` |
| `{managerId}` | Manager-ID aus `settings/managers` |
| `{playerId}` | Spieler-ID aus Kader, Markt oder Spielerkatalog |
| `{offerId}` | Kennung eines Angebots, siehe [Angebote](#angebote) |

IDs sind für KickTrack Zeichenketten, auch wenn Kickbase Zahlen liefert. Vor dem Einsetzen in einen Pfad prüft `api_id` sie: 1 bis 128 Zeichen, nur `A–Z`, `a–z`, `0–9`, `-` und `_`.

### Listen

Listen stehen meist unter `it`. Die meisten Parser akzeptieren auch ein Array auf oberster Ebene.

### Fehler

| HTTP-Status | Code beim Login | Code bei allen anderen Anfragen |
|---|---|---|
| 401 | `INVALID_CREDENTIALS` | `SESSION_EXPIRED` |
| 403 | `INVALID_CREDENTIALS` | `SESSION_EXPIRED` oder `KICKBASE_HTTP_ERROR`, siehe unten |
| 429 | `RATE_LIMITED` | `RATE_LIMITED` |
| 500–599 | `KICKBASE_UNAVAILABLE` | `KICKBASE_UNAVAILABLE` |
| sonstige | `KICKBASE_HTTP_ERROR` | `KICKBASE_HTTP_ERROR` |

Bei 403 prüft der Client das Token mit einem einzelnen `GET /v4/user/settings`. Wird auch das abgelehnt, gilt die Sitzung als abgelaufen, sonst ist nur die angefragte Ressource gesperrt. Die ursprüngliche Anfrage wird nicht wiederholt. Ein abgelehntes Token verwendet KickTrack nicht weiter.

Verbindungsfehler und Timeouts ergeben `NETWORK_ERROR`, unlesbare Antworten `INVALID_RESPONSE`. Bei sonstigen Fehlern übernimmt der Client den Text aus `message`, `msg` oder `error`, falls vorhanden.

Die Codes stammen von KickTrack, nicht von Kickbase. Konkrete Anfragelimits sind nicht bekannt.

## Endpunkte im Überblick

### Lesen

| Methode | Pfad | Zweck |
|---|---|---|
| GET | `/v4/user/settings` | eigenes Konto |
| GET | `/v4/leagues/selection` | Ligen des Kontos |
| GET | `/v4/leagues/{leagueId}/me` | eigener Ligakontext |
| GET | `/v4/leagues/{leagueId}/me/budget` | Budget |
| GET | `/v4/leagues/{leagueId}/settings/managers` | Manager der Liga |
| GET | `/v4/leagues/{leagueId}/ranking` | Rangliste und Spieltagspunkte |
| GET | `/v4/leagues/{leagueId}/managers/{managerId}/dashboard` | Kennzahlen eines Managers |
| GET | `/v4/leagues/{leagueId}/managers/{managerId}/squad` | Kader eines Managers |
| GET | `/v4/leagues/{leagueId}/managers/{managerId}/transfer` | Transfers eines Managers |
| GET | `/v4/leagues/{leagueId}/squad` | eigener Kader |
| GET | `/v4/leagues/{leagueId}/lineup` | Aufstellung, Antwort ungenutzt |
| GET | `/v4/leagues/{leagueId}/lineup/overview` | Aufstellung mit Punkten |
| GET | `/v4/leagues/{leagueId}/lineup/teams` | Vereine und Logos |
| GET | `/v4/leagues/{leagueId}/market` | Transfermarkt |
| GET | `/v4/leagues/{leagueId}/players/{playerId}` | Spielerdetails |
| GET | `/v4/leagues/{leagueId}/players/{playerId}/performance` | Punkte je Spieltag |
| GET | `/v4/leagues/{leagueId}/players/{playerId}/marketValue/365` | Marktwertverlauf |
| GET | `/v4/leagues/{leagueId}/players/{playerId}/transferHistory` | abgeschlossene Transfers |
| GET | `/v4/leagues/{leagueId}/players/{playerId}/transfers` | Angebote für ein Listing |
| GET | `/v4/competitions/1/players` | Spielerkatalog |
| GET | `/v4/competitions/1/players/{playerId}` | Spieler im Wettbewerb |
| GET | `/v4/competitions/1/playercenter/{playerId}` | Punkteereignisse eines Spieltags |
| GET | `/v4/competitions/1/teams/{teamId}/teamcenter` | Punkte aller Spieler eines Vereins am Spieltag |
| GET | `/v4/competitions/1/matchdays` | Spielplan und Ergebnisse |
| GET | `/v4/live/eventtypes` | Namen der Ereignistypen |

Vereinslogos lädt KickTrack zusätzlich per GET über den relativen Pfad aus dem Feld `tim`.

### Schreiben

| Methode | Pfad | Wirkung |
|---|---|---|
| POST | `/v4/user/login` | anmelden, Token ausstellen |
| POST | `/v4/leagues/{leagueId}/market/{playerId}/offers` | Gebot abgeben |
| DELETE | `/v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}` | eigenes Gebot zurückziehen |
| POST | `/v4/leagues/{leagueId}/market` | Spieler anbieten |
| DELETE | `/v4/leagues/{leagueId}/market/{playerId}` | Spieler vom Markt nehmen |
| POST | `/v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}/accept` | Angebot annehmen |
| POST | `/v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}/decline` | Angebot ablehnen |
| POST | `/v4/leagues/{leagueId}/market/{playerId}/sell` | direkt an Kickbase verkaufen |

## Anmeldung und Konto

Code: `kickbase/client.rs`, `kickbase/dto.rs`, `kickbase/account.rs`, `state/mod.rs`

### `POST /v4/user/login`

```json
{
  "em": "name@example.com",
  "pass": "<passwort>",
  "loy": false,
  "rep": {}
}
```

| Feld | Bedeutung |
|---|---|
| `em` | E-Mail-Adresse |
| `pass` | Passwort |
| `loy` | KickTrack sendet immer `false`; Bedeutung unbekannt |
| `rep` | KickTrack sendet immer ein leeres Objekt; Bedeutung unbekannt |

| Antwortfeld | Typ | Bedeutung |
|---|---|---|
| `tkn` | String | Zugriffstoken, Pflichtfeld |
| `tknex` | Zahl oder String | Ablaufzeit als Epoch-Wert oder RFC 3339 |

Den Ablauf bestimmt KickTrack in dieser Reihenfolge: `exp` aus dem Token, falls es ein JWT ist, dann `tknex`, dann sechs Tage nach der Anmeldung. Fünf Minuten vor Ablauf gilt das Token als abgelaufen.

Ein Endpunkt zum Erneuern des Tokens ist nicht bekannt. KickTrack meldet sich dafür neu an, sofern der Nutzer das Speichern der Zugangsdaten erlaubt hat.

### `GET /v4/user/settings`

Die Kontodaten stehen unter `u` oder auf oberster Ebene.

| Feld | Bedeutung |
|---|---|
| `i` | Nutzer-ID |
| `em` | E-Mail-Adresse |
| `unm` | Nutzername |

### `GET /v4/leagues/selection`

Die Liste steht unter `it`.

| Feld | Bedeutung |
|---|---|
| `i` | Liga-ID |
| `n` | Name der Liga |

## Liga und Manager

Code: `kickbase/account.rs`, `kickbase/league.rs`, `trading.rs`

### `GET /v4/leagues/{leagueId}/me`

| Feld | Bedeutung |
|---|---|
| `lnm` | Name der Liga |
| `mgc` | aktuelle Kadergröße |
| `mgm` | maximale Kadergröße |
| `b` | Budget, nur als Ersatz für `/me/budget` |

Fehlt `mgm`, rechnet der Client mit 18 Spielern.

### `GET /v4/leagues/{leagueId}/me/budget`

| Feld | Bedeutung |
|---|---|
| `b` | aktuelles Budget |
| `pbaa` | Budget nach Abzug der aktiven Gebote |

`pbaa` kann fehlen. Dann zieht KickTrack die sichtbaren eigenen Gebote (`uop` aus dem Markt) vom Budget ab.

### `GET /v4/leagues/{leagueId}/settings/managers` und `/ranking`

KickTrack führt beide Antworten über die Manager-ID zusammen. Werte aus `ranking` haben Vorrang.

| Feld | Bedeutung |
|---|---|
| `i` | Manager-ID |
| `unm` | Name |
| `uim` | Pfad des Profilbilds |
| `tv` | Teamwert |
| `prft` | Gewinn |
| `tp`, in `ranking` `sp` | Gesamtpunkte |
| `lp` | IDs der gewerteten Aufstellung des Spieltags, nur in `ranking`; leere Plätze sind `null` |
| `mdp` | Punkte des laufenden Spieltags, aus `ranking` (**Belegt**) |
| `ap` | Durchschnittspunkte |
| `mdw` | Spieltagssiege |
| `pl`, in `ranking` `spl` | Platz in der Saison |
| `isu` | Kennzeichen für den eigenen Manager, siehe Hinweis |

> **Eigener Manager.** Der Parser erwartet `isu`, `isUser`, `is_user` oder `me`. In den lokal gespeicherten Daten war trotz regelmäßiger Aktualisierung kein Manager so markiert. Das Kennzeichen kommt also vermutlich nicht an. KickTrack vergleicht deshalb die Nutzer-ID aus `/v4/user/settings` mit den Manager-IDs der Liga (**Annahme**: beide sind gleich). Ohne Treffer gilt der zuletzt gespeicherte eigene Manager.

Die Spieltagsnummer sucht das Live-Center in `ranking` unter `day`, `dn`, `md`, `matchday`, `dayNumber` oder `currentMatchday`, auch verschachtelt.

### `GET /v4/leagues/{leagueId}/managers/{managerId}/dashboard`

Liefert dieselben Kennzahlen für einen Manager. Vorhandene Werte überschreiben `settings/managers` und `ranking`.

`ph` enthält vergangene Spieltage und darf nicht als Live-Punktzahl verwendet werden (**Belegt**).

### `GET /v4/leagues/{leagueId}/managers/{managerId}/squad`

Gleiches Format wie der [eigene Kader](#get-v4leaguesleagueidsquad).

### `GET /v4/leagues/{leagueId}/managers/{managerId}/transfer`

| Parameter | Bedeutung |
|---|---|
| `start` | Anzahl der zu überspringenden Einträge; bei der ersten Seite weglassen |

| Feld | Bedeutung |
|---|---|
| `pi` | Spieler-ID |
| `pn` | Spielername |
| `tid` | Vereins-ID |
| `tty` | Transferart: `1` Kauf, `2` Verkauf |
| `trp` | Transferpreis |
| `dt` | Zeitpunkt in UTC, z. B. `2026-11-06T04:39:58Z` (**Belegt**) |

Der Client lädt höchstens acht Seiten. Er hört auf, wenn eine Seite weniger als 20 oder keine neuen Einträge enthält. Die Seitengröße 20 ist **abgeleitet**.

## Kader und Aufstellung

Code: `kickbase/squad.rs`, `commands/squad.rs`, `commands/live.rs`

### `GET /v4/leagues/{leagueId}/squad`

Die Liste steht unter `it`.

| Feld | Bedeutung |
|---|---|
| `i` | Spieler-ID |
| `n` | Anzeigename |
| `fn` | Vorname; fehlt bei vielen Spielern (**Belegt**) |
| `tid` | Vereins-ID |
| `pos` | [Position](#position) |
| `mv` | Marktwert |
| `tfhmvt` | Marktwertänderung in 24 Stunden |
| `mvgl` | Gewinn oder Verlust beim Marktwert (**Abgeleitet**) |
| `sdmvt` | längerfristige Marktwertänderung, Zeitraum unbekannt (**Abgeleitet**) |
| `p` | Gesamtpunkte |
| `ap` | Durchschnittspunkte |
| `st` | [Status](#spielerstatus) |
| `stl` | Liste der Statuscodes, als Zahlen oder Objekte |
| `stxt` | Text zum Status |

### `GET /v4/leagues/{leagueId}/lineup/overview`

Zeigt die aktuelle Aufstellung, auch wenn die Rangliste noch den vorigen Spieltag wertet. Die Antwort enthält **keine** Spieltagspunkte; `ap` ist der Durchschnitt.

| Feld | Bedeutung |
|---|---|
| `lp[]` | aufgestellte Spieler |
| `lp[].pi` | Spieler-ID |
| `lp[].n` | Name |
| `lp[].pos` | Position |
| `lp[].tid` | Vereins-ID |
| `lp[].st` | Status |

Die Live-Seite nimmt die gewertete Elf aus `ranking` (`lp`), ergänzt Namen und Vereine aus dieser Antwort oder der lokalen Datenbank und lädt die Punkte über die [Vereinsseite](#get-v4competitions1teamsteamidteamcenter).

### `GET /v4/leagues/{leagueId}/lineup/teams`

| Feld | Bedeutung |
|---|---|
| `tms` | Liste der Vereine |
| `tms[].tid` | Vereins-ID |
| `tms[].tim` | relativer Pfad des Logos |

### `GET /v4/leagues/{leagueId}/lineup`

Wird nur bei „Alle Daten aktualisieren“ abgerufen. KickTrack wertet die Antwort nicht aus.

## Transfermarkt lesen

Code: `kickbase/market.rs`, `commands/market.rs`

### `GET /v4/leagues/{leagueId}/market`

Die Liste steht unter `it`. `tid`, `pos`, `mv`, `tfhmvt`, `p`, `ap`, `st`, `stl` und `stxt` bedeuten dasselbe wie im Kader.

| Feld | Bedeutung |
|---|---|
| `pi`, sonst `i` | Spieler-ID |
| `pn`, sonst `n` | Name |
| `fn`, `ln` | Vor- und Nachname |
| `prc` | Angebotspreis |
| `u` | Verkäufer; fehlt oder `null` bei Kickbase |
| `u.i`, `u.unm` | ID und Name des Verkäufers |
| `uop` | eigenes Gebot |
| `uoid` | Kennung des eigenen Gebots |
| `ofc` | Zahl der Managerangebote |
| `ofs` | sichtbare Angebote |
| `exs` | Restzeit in Sekunden ab Abruf |
| `isn` | neu auf dem Markt |

Für Angebote auf eigene Spieler ist diese Antwort nicht zuverlässig (**Belegt**). Dafür den nächsten Endpunkt nutzen.

### `GET /v4/leagues/{leagueId}/players/{playerId}/transfers`

Liefert die Angebote für einen gelisteten Spieler. KickTrack fragt ihn nur für eigene Listings ab.

#### Angebote

| Feld | Bedeutung |
|---|---|
| `uoid`, sonst `ui` oder `u.i` | Nutzer-ID des Bieters |
| `unm`, sonst `u.unm` | Name des Bieters |
| `uop`, sonst `prc` | Gebotshöhe |
| `oi`, sonst `i` | Kennung des Angebots |

Als `{offerId}` verwendet KickTrack zuerst die ID des Bieters und erst danach die Angebotskennung.

Das Direktangebot von Kickbase steht nicht in `ofs` und zählt nicht zu `ofc` (**Belegt**). KickTrack ergänzt es selbst mit dem aktuellen Marktwert als Preis.

## Transfermarkt schreiben

Code: `commands/market.rs`

> **Diese Aufrufe verändern den echten Spielstand.** Es gibt keine bekannte Testumgebung. Niemals automatisch wiederholen, auch nicht nach Timeout, 429 oder 5xx: Der erste Aufruf kann trotzdem gewirkt haben.

Eine leere Antwort gilt als Erfolg. Den Inhalt der Antwort wertet KickTrack nicht aus.

### Gebot abgeben

`POST /v4/leagues/{leagueId}/market/{playerId}/offers`

```json
{ "price": 12500000 }
```

Direkt vorher lädt KickTrack `me`, `me/budget`, `squad` und `market` neu und lehnt das Gebot ab, wenn eine dieser Bedingungen verletzt ist:

1. Der Spieler ist noch auf dem Markt.
2. Das Gebot liegt nicht unter dem Marktwert, sofern dieser bekannt ist.
3. Im Kader ist noch Platz.
4. Das Gebot hält die Kreditgrenze von 33 % ein.

Die Kreditgrenze berechnet KickTrack so:

```text
verfügbar   = Budget nach aktiven Geboten + bisheriges Gebot auf diesen Spieler
Kaderwert'  = max(0, Kaderwert + min(verfügbar, 0))
Minimum     = -floor(Kaderwert' × 0,33)
Höchstgebot = max(0, verfügbar − Minimum)
```

Diese Prüfungen sind Regeln von KickTrack. Wie Kickbase selbst prüft, ist nicht dokumentiert.

### Gebot zurückziehen

`DELETE /v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}`, ohne Body.

### Spieler anbieten

`POST /v4/leagues/{leagueId}/market`

```json
{ "pi": "<playerId>", "prc": 12500000 }
```

Zum Ändern des Preises sendet KickTrack denselben Aufruf erneut.

### Spieler vom Markt nehmen

`DELETE /v4/leagues/{leagueId}/market/{playerId}`, ohne Body.

### Angebot annehmen oder ablehnen

`POST /v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}/accept`
`POST /v4/leagues/{leagueId}/market/{playerId}/offers/{offerId}/decline`

Beide ohne Body. Eine Annahme verkauft den Spieler.

### An Kickbase verkaufen

`POST /v4/leagues/{leagueId}/market/{playerId}/sell`, ohne Body. Verkauft sofort zum aktuellen Marktwert.

## Spieler

Code: `kickbase/player.rs`, `commands/player.rs`, `portraits/`

### `GET /v4/leagues/{leagueId}/players/{playerId}`

Die Daten stehen auf oberster Ebene oder in einem Objekt unter `p`. KickTrack liest `i`, `pn`, `fn`, `ln`, `tid`, `pos`, `mv`, `tfhmvt`, `mvgl`, `p`, `ap`, `st`, `stl` und `stxt` mit derselben Bedeutung wie im Kader. Gesamtpunkte können auch unter `tp` stehen.

### `GET /v4/leagues/{leagueId}/players/{playerId}/performance`

Die Antwort kann mehrere Saisons enthalten. KickTrack nimmt die Saison mit `cur` oder `mdst`, bei mehreren die mit dem höchsten `ti`.

| Feld | Bedeutung |
|---|---|
| `ti` | Saison |
| `cur` | aktueller oder nächster Spieltag |
| `mdst` | [Spieltagsstatus](#spieltags--und-spielstatus) |
| `ph` | Liste der Spieltage |
| `ph[].day` | Spieltag |
| `ph[].p` | Punkte |
| `ph[].mp` | Minuten |
| `ph[].st` | Status an diesem Spieltag |
| `ph[].t1`, `ph[].t2` | Heim- und Auswärtsverein |
| `ph[].t1g`, `ph[].t2g` | Tore |
| `ph[].pt` | Verein des Spielers |

`ph` enthält alle 34 Spieltage, auch künftige mit Platzhalterwerten (**Belegt**). Diese müssen über `cur` und `mdst` herausgefiltert werden.

### `GET /v4/leagues/{leagueId}/players/{playerId}/marketValue/365`

Die Liste steht unter `it`. `365` ist der Zeitraum in Tagen. Andere Werte nutzt KickTrack nicht.

| Feld | Bedeutung |
|---|---|
| `dt` | ganze Tage seit dem 1.1.1970 (**Belegt**) |
| `mv` | Marktwert, teils als Gleitkommazahl (**Belegt**) |

`mv: 0` steht für einen fehlenden Wert und wird übersprungen. Wie ein Tag zu lesen ist, steht unter [Zeit und Marktwerte](#zeit-und-marktwerte).

### `GET /v4/leagues/{leagueId}/players/{playerId}/transferHistory`

| Feld | Bedeutung |
|---|---|
| `dt` | Zeitpunkt |
| `trp` | Transferpreis |
| `u` | ID des aufnehmenden Managers (**Abgeleitet**); fehlt beim Verkauf an Kickbase |
| `unm` | Name des Managers |
| `t` | Transferart, Werte unbekannt |

Der Vorbesitzer steht nicht in der Antwort. KickTrack leitet ihn aus dem Empfänger des vorherigen Transfers ab; beim ältesten Eintrag bleibt er unbekannt.

Nicht mit `/transfers` verwechseln: `transferHistory` enthält abgeschlossene Transfers, `transfers` die offenen Angebote.

### `GET /v4/competitions/1/players/{playerId}?leagueId={leagueId}`

KickTrack liest hier nur den vollständigen Namen für die Bildzuordnung, zuerst aus `fullName`, `full_name`, `fnm`, `pn` oder `n`, sonst aus `fn` und `ln`.

## Wettbewerb und Live-Daten

`1` ist in allen Pfaden die Bundesliga. Andere Wettbewerbe nutzt KickTrack nicht.

Code: `commands/squad.rs`, `commands/analytics.rs`, `kickbase/player.rs`

### `GET /v4/competitions/1/players`

| Parameter | Bedeutung |
|---|---|
| `position` | `0` alle, `1` bis `4` siehe [Position](#position) |
| `sorting` | KickTrack sendet immer `1`; Bedeutung unbekannt |

Die Antwort ist auf 25 Einträge begrenzt, der Positionsfilter wirkt (**Belegt**). Ein Abruf mit `position=0` ist deshalb kein vollständiger Spielerkatalog.

Gelesen werden `i`, `n`, `fn`, `ln`, `tid`, `pos`, `mv`, `ap` und `p`.

### `GET /v4/competitions/1/teams/{teamId}/teamcenter`

| Parameter | Bedeutung |
|---|---|
| `dayNumber` | Nummer des Spieltags |

| Feld | Bedeutung |
|---|---|
| `it[].i` | Spieler-ID |
| `it[].p` | Punkte des Spielers an diesem Spieltag |

Die Feldnamen stammen aus der Beispielantwort der Community-Sammlung `kevinskyba/kickbase-api-doc`.

### `GET /v4/competitions/1/matchdays`

| Feld | Bedeutung |
|---|---|
| `it[]` | Spieltage |
| `it[].day` | Nummer des Spieltags |
| `it[].it`, sonst `it[].ms` | Spiele; beide Namen kamen vor (**Belegt**) |
| `mi` | Spiel-ID |
| `t1`, `t2` | Heim- und Auswärtsverein |
| `t1sy`, `t2sy` | Kürzel |
| `t1g`, `t2g` | Tore |
| `dt` | Anstoß |
| `st` | [Spielstatus](#spieltags--und-spielstatus) |

### `GET /v4/competitions/1/playercenter/{playerId}`

| Parameter | Bedeutung |
|---|---|
| `leagueId` | Liga-ID |
| `dayNumber` | Spieltag |

KickTrack sucht rekursiv nach Ereignissen: `eti` (oder `ti`, `i`) ist der Typ, `p` der Punktwert, `c` die Anzahl. Gewertet werden nur Typen aus `/v4/live/eventtypes` mit höchstens 250 Punkten.

Die Antwort enthält mehrere verschachtelte Punktwerte. Die Gesamtpunktzahl daher immer aus `performance` nehmen (**Belegt**).

### `GET /v4/live/eventtypes`

| Feld | Bedeutung |
|---|---|
| `i` | ID des Ereignistyps |
| `ti` | Bezeichnung |

## Codes und Aufzählungen

### Position

| Wert | Position |
|---|---|
| `1` | Tor |
| `2` | Abwehr |
| `3` | Mittelfeld |
| `4` | Sturm |

### Spielerstatus

| Wert | Bedeutung |
|---|---|
| `0` | fit |
| `1` | verletzt |
| `2` | angeschlagen |
| `4` | Aufbautraining |
| `8` | rot gesperrt |
| `16` | gelb-rot gesperrt |
| `32` | gelb gesperrt |
| `64` | nicht im Kader |
| `128` | nicht in der Liga |
| `256` | abwesend |

Ist `stl` leer, liest die Oberfläche `st` als Bitmaske: `3` bedeutet dann verletzt und angeschlagen. Dass Kickbase Werte so kombiniert, ist **abgeleitet**. Die Zuordnung steht in `src/components/player-status/PlayerStatus.tsx`.

### Spieltags- und Spielstatus

| Wert | `mdst` (Spieltag) | `st` (Spiel) |
|---|---|---|
| `0` | bevorstehend | nicht beendet |
| `1` | läuft | nicht beendet |
| `2` | beendet | beendet |

Bei Spielen unterscheidet KickTrack nur zwischen `2` und allen anderen Werten. Wie verlegte Spiele gekennzeichnet sind, ist unbekannt.

## Zeit und Marktwerte

- Kickbase aktualisiert Marktwerte täglich gegen 22:00 Uhr (`Europe/Berlin`).
- Ein Verlaufseintrag für Tag T enthält den Wert nach der Aktualisierung an T. Er gilt bis zur Aktualisierung am Folgetag (**Belegt**).
- Vor 22 Uhr entspricht der aktuelle `mv` also dem Eintrag von gestern.
- `tfhmvt` ist vor 22 Uhr der Schritt von vorgestern auf gestern. Dieser Schritt steht bereits im Verlauf und darf nicht zusätzlich gezählt werden.
- Transferzeitpunkte sind UTC. Für Tagesvergleiche zuerst nach `Europe/Berlin` umrechnen. Bei einem Transfer vor 22 Uhr gilt der Marktwert des Vortags.

Grundlage für die Lesart von Tag T ist ein Abgleich lokal gespeicherter Daten ab Oktober 2026: In 1.462 von 1.465 Fällen stimmte der vor der Aktualisierung abgerufene Marktwert mit dem Verlaufseintrag des Vortags überein.

Geldbeträge sind ganze Euro.

## Regeln für Änderungen am Client

1. IDs vor jedem Einsetzen in einen Pfad mit `api_id` prüfen.
2. Schreibende Aufrufe höchstens einmal senden. Ein neues Token darf nur vorher geholt werden.
3. Abfragen pro Spieler bündeln und begrenzen. Marktwertverläufe, Formdaten und Managerkader teilen sich vier gleichzeitige Anfragen.
4. Nur lesende Sammelabfragen wiederholen, und nur bei 429 oder 5xx mit wachsender Pause ab 0,5 Sekunden. Formdaten: höchstens zwei Wiederholungen, Marktwertverläufe höchstens drei.
5. Neue Felder als optional behandeln. Fehlende Werte nicht als 0 anzeigen.
6. Tokens, Passwörter und vollständige Antworten nie protokollieren.
7. Beispiele in Tests und Dokumentation anonymisieren.

Bei einem neuen Endpunkt diese Seite im selben Commit ergänzen und einen Parser-Test mit anonymisierten Daten hinzufügen.

## Offene Punkte

| Frage | Bedeutung für KickTrack |
|---|---|
| Entspricht die Nutzer-ID aus `/v4/user/settings` immer der Manager-ID? | Trading-Auswertung, Live-Center und Ligaansicht erkennen darüber den eigenen Manager. |
| Gibt es Paginierung im Spielerkatalog? | Ohne sie bleiben Vornamen und Vergleichsdaten auf 25 Einträge je Abruf begrenzt. |
| Welche Anfragelimits gelten? | Bestimmt, wie weit Abfragen parallel laufen dürfen. |
| Wann antwortet Kickbase mit 403? | KickTrack unterscheidet abgelaufene Sitzung und gesperrte Ressource über eine zusätzliche Leseanfrage. |
| Wie kennzeichnet Kickbase verlegte Spiele? | Betrifft die Auswahl des nächsten Spieltags. |
| Welchen Zeitraum umfasst `sdmvt`? | Nötig für eine korrekte Beschriftung. |
