# KickTrack 0.8.34

Desktop-App für Kickbase auf Basis von Tauri, React und TypeScript. Das Rust-Backend kapselt Kickbase-Zugriffe, lokale Persistenz und autoritative Write-Preflights; das React-Frontend stellt Markt, Kader, Liga, Analysen und Player Detail dar.

## Technischer Überblick

<p align="center">
  <img src="docs/images/kicktrack-technical-overview.svg" alt="KickTrack – technischer Überblick: Oberfläche, Rust-Backend, externe Dienste, lokaler Speicher und die Abläufe beim Laden von Daten und beim Bieten" width="100%">
</p>

Die Oberfläche holt ihre Daten über das Rust-Backend. Das Backend fragt Kickbase und FotMob ab und speichert Historie, Bilder und Anmeldung lokal. Unten zeigt die Grafik zwei typische Abläufe: Daten laden und ein Gebot abgeben. Sie ist eine SVG-Datei und lässt sich mit jedem Texteditor anpassen.

## Aktueller Stand

- Transfermarkt mit Geboten, Verkäufen, Restzeit, Marktwert-/Punktesignalen und Budgetplaner.
- Kader- und Ligaansichten inklusive nächstem Spieltag und Managerdetails.
- Vollbild-Player-Detail mit Marktwertverlauf, Tagesänderungen, Zeitraumstatistik, Liga-Transfers, Punktehistorie, Fair Value, Restprogramm und Punkte-Aufschlüsselung.
- Ligaweite Fair-Value-Analyse mit logarithmischem Marktwert-/Punkte-Diagramm, Positionskurven und ±25-%-Band. „Mein Kader“ zeigt die bewerteten Spieler aus deiner Kaderliste der gewählten Liga, einschließlich eigener Transfermarktangebote.
- Aufstellungsplaner mit Formation, manuellen Wechseln und transparenten Expected Points aus Saisonwert, Form, Status und Heim-/Auswärtsspiel.
- Transfer-Simulator mit Punkte-Effekt, Budgetprüfung und punkteschonender Verkaufskombination ohne automatische Kickbase-Aktion.
- Merkliste je Liga (bis zu 30 Spieler) mit Hinweisen auf neue und ablaufende Angebote, Statuswechsel und große Marktwertsprünge. KickTrack prüft sie alle 5 Minuten, solange die App läuft; Hinweise erscheinen in der App und durch Blinken in der Taskleiste.
- Gegnerstärke als Heatmap: die nächsten fünf Spieltage aller Vereine, getrennt für Tor/Abwehr, Mittelfeld und Sturm.
- Gewinner und Verlierer des Tages auf der Übersicht: größte Marktwertänderungen in Liga, Transfermarkt oder eigenem Kader.
- Prognose-Bilanz: vergleicht die 22-Uhr-Prognosen der letzten 30 Tage mit den tatsächlichen Änderungen.
- Live-Spieltag-Center mit Manager-Ranking, eigener Aufstellung und Aktualisierung alle 30 Sekunden.
- Markt- und Kadertabellen mit direkt sichtbarem MW-Verlauf und aktueller Spieltagsform.
- Lokale SQLite-Persistenz für historische Daten, Transfers, Portraits und Analytics.
- Gebote werden doppelt geprüft: lokaler Frontend-Preflight für Feedback und autoritativer Rust-Preflight direkt vor dem Kickbase-Write.
- Optionaler Dauerlogin: Nach ausdrücklicher Aktivierung liegen Zugangsdaten ausschließlich im Windows Credential Manager; KickTrack erneuert ablaufende Kickbase-Tokens vor der nächsten Anfrage.

Beim normalen Login wird kein Passwort gespeichert. „Dauerhaft angemeldet bleiben“ ist standardmäßig deaktiviert und kann jederzeit durch Abmelden widerrufen werden. Weil Kickbase keine dokumentierte Refresh-Token-Schnittstelle bereitstellt, erfolgt die Erneuerung über eine neue Anmeldung mit den geschützten Zugangsdaten. Lehnt Kickbase ein Token vorzeitig ab, wird es verworfen und vor der nächsten Anfrage erneuert; ohne gespeicherte Zugangsdaten führt KickTrack zurück zum Login. Schreibende Requests werden dabei nie automatisch wiederholt.

## Sicherheit des öffentlichen Repositories

Sicherheitsprobleme und mögliche Credential-Leaks bitte nicht als öffentliches Issue melden. Der vorgesehene Meldeweg und die unterstützten Versionen stehen in [SECURITY.md](SECURITY.md). Die empfohlenen GitHub-Schalter für Secret Scanning, Push Protection, Actions und das Default-Branch-Ruleset sind in [docs/PUBLIC_REPOSITORY_SECURITY.md](docs/PUBLIC_REPOSITORY_SECURITY.md) dokumentiert.

## Entwicklungssetup

Voraussetzungen: Node.js/npm sowie eine funktionierende Rust-/Tauri-Toolchain.

```bash
npm ci
npm run tauri dev
```

### Schriften und Logos selbst besorgen

Die Schriften und das Logo von Kickbase sowie die Vereinslogos sind rechtlich geschützt und **nicht Teil dieses Repositories**. Wer sie verwenden möchte, muss sie sich selbst besorgen und klären, ob er sie nutzen darf:

| Dateien | Ordner |
|---|---|
| Schriften (`.woff2`) | `src/assets/fonts/` |
| Kickbase-Logo (`kickbase-wordmark-white.svg`) | `public/branding/` |
| Vereinslogos (`<Vereins-ID>.png`) | `src/assets/teams/` |

Die genauen Dateinamen stehen in [src/assets/branding/README.md](src/assets/branding/README.md). Ohne diese Dateien lässt sich KickTrack trotzdem bauen und benutzen. Es zeigt dann Systemschriften und den Schriftzug „KickTrack“, Vereinslogos fehlen.

Relevante Checks:

```bash
npm test
npm run typecheck
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

`npm test` verwendet den eingebauten Node-Test-Runner und benötigt keine zusätzliche Test-Library.

## Portable Windows-Version

Eine eigenständige Release-EXE mit eingebettetem Frontend wird über die Tauri-CLI gebaut und anschließend gezippt:

```powershell
powershell -ExecutionPolicy Bypass -File .\build-portable.ps1
```

Das Ergebnis liegt als `KickTrack-0.8.34-portable.zip` im Projektverzeichnis. Ein direktes `cargo build --release` reicht nicht aus, weil dabei Tauri ohne sein Release-`custom-protocol` gebaut werden kann und die Anwendung anschließend fälschlich `localhost` aufruft.

## Architektur

- `src/features/*`: fachlich geschnittene React-Features.
- `src/components/*`: wiederverwendbare UI-Komponenten, z. B. `DataTable`, `SideDrawer` und `PageState` für Laden, Fehler und leere Seiten.
- `src/lib/*`: kleine, projektweite Hilfen und fachliche Defaults.
- `src-tauri/src/commands/*`: Tauri-Commands und Write-Preflights.
- `src-tauri/src/kickbase/*`: Kickbase-HTTP-/Parsing-Schicht; `json.rs` liest die uneinheitlichen Felder an einer Stelle.
- `src-tauri/src/mv_prediction/*`: Marktwertprognose, Berechnung in `model.rs` ohne Datenbankzugriff.
- `src-tauri/src/portraits/*`: Spielerbilder und FotMob-Suche.
- `src-tauri/src/db/*`: SQLite-Schema, Migrationen und Persistenz.

Beim Start werden versionierte, idempotente Migrationen ausgeführt. Sie legen auch auf einer vollständig neuen Installation alle Tabellen für Marktwert-Historie, Dashboard-Snapshots, Merkliste und Prognosen an; bestehende AppData-Daten werden nicht zurückgesetzt.

Kickbase-spezifische Defaultregeln wie Kaderlimit und Kreditquote sind pro Runtime zentral definiert. API-Werte haben Vorrang; Defaults greifen nur, wenn Kickbase keinen Wert liefert.

## Changelog

### 0.8.34

- Merkliste mit Hinweisen und Gegnerstärke-Heatmap ergänzt.
- Übersicht zeigt Gewinner und Verlierer des Tages, die Prognose-Bilanz und einen Countdown bis zum ersten Anstoß des nächsten Spieltags.
- Gebote: Eingabefeld mit Tausenderpunkten und Rückfrage, wenn ein Gebot mindestens 25 % über Marktwert und Preis liegt.
- Alle Seiten verwenden dieselben Seitenköpfe, Kennzahlen und Filter; Fachbegriffe sind durch verständliche deutsche Texte ersetzt.
- Ligaübersicht lädt die Manager gleichzeitig statt nacheinander.
- Schriften und Logos von Kickbase sowie Vereinslogos sind nicht mehr Teil des Repositories und müssen selbst besorgt werden.
- Fair Value in Markt und Player-Detail verwendet dasselbe Ligamodell wie die Fair-Value-Seite.
- Oberfläche vereinheitlicht: Mindestschriftgröße 12 px, bessere Kontraste, sichtbarer Tastaturfokus, einheitliche Tabellen, Seitenleisten und Lade-/Fehlerzustände, neue Trend-Symbole.
- Frontend und Rust-Backend in kleinere Module zerlegt und doppelte Hilfsfunktionen zusammengeführt; Prognosen werden gebündelt gespeichert, ein abgebrochener Backtest lässt den alten Stand bestehen.
- Marktwert- und Fair-Value-Diagramm nutzen die volle Breite; markierter Tag und Infofeld sitzen genau an der Maus bzw. am Punkt, Höchst- und Tiefstwert sind nicht mehr vertauscht.
- Kader, Markt und Liga verteilen den Platz in breiten Fenstern auf alle Spalten statt nur auf die Namensspalte.
- Live-Seite zeigt Saisonrang, Gesamtpunkte und die Spieltagspunkte der eigenen gewerteten Elf.
- Transfers im Spielerdetail erscheinen als „von → zu“.
- App- und Portable-Version auf 0.8.34 angehoben.

### 0.8.33

- Gemeinsames Expected-Points-Modell für Aufstellungsplanung und Transfersimulation ergänzt; Berechnung und Statusabschläge bleiben sichtbar und testbar.
- Aufstellungsplaner mit sieben Formationen, automatischer bester Elf und manuellen positionsgleichen Wechseln ergänzt.
- Transfer-Entscheidungssimulator ergänzt: Kaufpreis, Budget, Kaderlimit, bis zu drei Verkäufe und Punkte-Effekt werden rein lesend durchgerechnet.
- Live-Spieltag-Center mit aktuellem Manager-Ranking, optionalen Beiträgen der eigenen Aufstellung und 30-Sekunden-Aktualisierung ergänzt.
- App- und Portable-Version auf 0.8.33 angehoben.

### 0.8.32

- Fair-Value-Seite mit ligaweiter Datenbasis aus allen Managerkadern und dem Transfermarkt ergänzt; die Kaderabfragen laufen begrenzt parallel und Teilausfälle werden sichtbar ausgewiesen.
- Positionsabhängige Fair-Value-Kurven, logarithmisches Marktwert-/Punkte-Diagramm, ±25-%-Bewertung sowie Positions-, Markt-, Kader- und Fitnessfilter ergänzt.
- Vollbild-Player-Detail um Marktwert-Tagesänderungen, Zeitraumstatistik und Transfers anderer Spieler erweitert.
- App-Version dauerhaft in der Seitenleiste sichtbar gemacht.

### 0.8.31

- Dauerlogin mit proaktiver Token-Erneuerung über den Windows Credential Manager; sichere Opt-in-Voreinstellung und vollständiges Entfernen beim Logout.
- Markt-Formdaten werden gebündelt und begrenzt parallel geladen statt mit einer Anfrage pro Tabellenzeile.
- Fehlende Tabellen für frische SQLite-Installationen ergänzt und tägliche Kickbase-Historien ohne vorheriges Löschen gespeichert.
- Einheitliche `Europe/Berlin`-Semantik für Datumsgrenzen, validierte API-IDs, restriktive CSP und reduzierte Tauri-Berechtigungen.
- Lazy Loading für große Seiten, doppelte Provider entfernt sowie Typecheck-, Test-, Build- und CI-Kommandos ergänzt.
- Player Detail lädt die Marktwert-Historie primär über Kickbases 365-Tage-Endpunkt und schneidet die bestehenden 7T/30T/90T/1J-Ansichten weiterhin lokal.
- Lokale SQLite-Historie bleibt als Fallback erhalten und wird mit der Kickbase-Historie nach Datum zusammengeführt; Kickbase gewinnt bei überlappenden Tagen.
- Lücken in älteren lokalen Marktwert-Snapshots führen dadurch nicht mehr zu leeren kurzen Zeiträumen; ältere lokale Daten außerhalb des 365-Tage-Fensters bleiben für „Gesamt“ erhalten.
- Parser- und Merge-Regressionstests für die Marktwert-Historie ergänzt.
- Player Detail als eigene Route ausgebaut; tägliche MW-Änderungen, Hoch/Tief, Serien, Schwankung, letzte Messwerte und die Kickbase-Transferhistorie der aktiven Liga ergänzt.

### 0.8.30

- Datenbank-Persistenz entlang klarer Verantwortlichkeiten in `db/migrations.rs`, `db/portraits.rs` und `db/transfers.rs` aufgeteilt; `db/mod.rs` bleibt der schlanke Einstieg für gemeinsame Stammdaten und Refresh-Snapshots.
- Debug-Ausgaben im Rust-Backend über ein gemeinsames Debug-Makro geführt; Debug-Logs werden nur in Debug-Builds ausgegeben.
- Frontend-Debug-/Warn-Ausgaben über `src/lib/logging.ts` vereinheitlicht und auf Development-Builds begrenzt.
- Keine neue Logging- oder Architektur-Dependency eingeführt; bestehende Contracts und Persistenzlogik bleiben unverändert.

### 0.8.28

- Player Detail: verbliebene `any`-Props und Breakdown-Items präzise typisiert.
- Business-Regeln: Default-Kaderlimit und 33-%-Kreditquote im Frontend zentralisiert; Rust-Preflight verwendet benannte Konstanten statt Magic Numbers.
- Repository-Hygiene: lokale `KickTrack-*.zip`-Artefakte werden ignoriert.
- README konsolidiert und veralteten Tauri-Template-/Duplikattext entfernt.

### 0.8.27

- Session-/Infrastrukturfehler werden nicht mehr als ausgeloggter Zustand verschluckt.
- Debug-Logging auf notwendige Metadaten reduziert.
- Kritische Gebots-/Budgetlogik mit Regressionstests abgesichert.

### 0.8.26

- Fair-Value-Referenz und Fixture Intelligence im Player Detail.
- Marktfilter für Hot, Effizient und eigene Gebote.
- Budget-Fallback bei fehlendem Kickbase-`pbaa`.

### 0.8.21–0.8.25

- Transfermarkt-Lesbarkeit, Punkte/Mio., nächster Gegner, Gebots-Sicherheitsprüfungen und Analysefunktionen schrittweise erweitert.

## Projektregeln

Änderungen sollen die bestehende Architektur erhalten, klein und überprüfbar bleiben und soweit möglich mit Tests, Typecheck/Build und Rust-Checks verifiziert werden. Keine Secrets oder rohe sensible API-Payloads committen oder loggen.
