<div align="center">

# KickTrack

**Desktop-App für Kickbase-Manager: Marktwerte, Transfers, Aufstellung und Analysen an einem Ort.**

[![CI](https://github.com/SimonSta95/Kicktrack/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SimonSta95/Kicktrack/actions/workflows/ci.yml) ![Version](https://img.shields.io/badge/Version-0.8.35-ff4600) ![Plattform](https://img.shields.io/badge/Plattform-Windows-2b2f36) ![Tauri](https://img.shields.io/badge/Tauri-2-2b2f36) ![React](https://img.shields.io/badge/React-19-2b2f36) ![Rust](https://img.shields.io/badge/Backend-Rust-2b2f36)

[Funktionen](#funktionen) · [Einblicke](#einblicke) · [Portable Version](#portable-windows-version) · [Technik](#technischer-überblick) · [Entwicklung](#entwicklung) · [Changelog](CHANGELOG.md)

<img src="docs/images/screenshots/uebersicht.png" alt="KickTrack: Übersicht mit Budget, Countdown, Geboten und Prognose-Bilanz" width="100%">

</div>

> [!NOTE]
> KickTrack ist ein privates, inoffizielles Projekt und steht in keiner Verbindung zu Kickbase. Es nutzt eine nicht dokumentierte Schnittstelle, die sich jederzeit ändern kann. Alle Bilder zeigen erfundene Spieler und Beispieldaten.

## Funktionen

**Transfermarkt**
- Angebote mit Restzeit, Marktwertverlauf, Form, Punkten pro Million und Fair Value
- Bieten, Gebote zurückziehen, Spieler verkaufen und Angebote annehmen
- Rückfrage bei auffällig hohen Geboten, Budgetplaner und Handelsbilanz

**Kader und Planung**
- Beste Elf für sieben Formationen, mit manuellen Wechseln und nachvollziehbaren erwarteten Punkten
- Transfer-Simulator mit Punkte-Effekt, Budgetprüfung und passenden Verkäufen, ohne echte Aktion bei Kickbase
- Countdown bis zum ersten Anstoß des nächsten Spieltags

**Analysen**
- Marktwertprognose für 22 Uhr und eine Prognose-Bilanz, die sie mit den echten Änderungen vergleicht
- Gewinner und Verlierer des Tages in Liga, Transfermarkt oder eigenem Kader
- Fair Value aus allen Kadern deiner Liga und Gegnerstärke der nächsten fünf Spieltage
- Spielerdetail mit Marktwerthistorie, Statistik, Punkten, Restprogramm und Transfers

**Liga und Live**
- Rangliste, Kader der anderen Manager und Live-Punkte am Spieltag
- Merkliste mit bis zu 30 Spielern je Liga: KickTrack prüft sie alle 5 Minuten, solange die App läuft, und meldet neue und ablaufende Angebote, Statuswechsel und große Marktwertsprünge

## Einblicke

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/screenshots/markt.png"><img src="docs/images/screenshots/markt.png" alt="Transfermarkt"></a>
<br><b>Transfermarkt</b><br>Preis, Restzeit, Form und Fair Value auf einen Blick, Gebote direkt aus der Tabelle
</td>
<td width="50%" valign="top">
<a href="docs/images/screenshots/kader.png"><img src="docs/images/screenshots/kader.png" alt="Kader"></a>
<br><b>Kader</b><br>Marktwertverlauf, 22-Uhr-Prognose, Dynamik und Form deiner Spieler
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/screenshots/planer.png"><img src="docs/images/screenshots/planer.png" alt="Planer"></a>
<br><b>Planer</b><br>Beste Elf je Formation und die Wirkung eines Transfers auf Punkte und Budget
</td>
<td width="50%" valign="top">
<a href="docs/images/screenshots/fair-value.png"><img src="docs/images/screenshots/fair-value.png" alt="Fair Value"></a>
<br><b>Fair Value</b><br>Welche Spieler für ihre Punkte günstig oder teuer sind
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/screenshots/spieler.png"><img src="docs/images/screenshots/spieler.png" alt="Spielerdetail"></a>
<br><b>Spielerdetail</b><br>Marktwert, Statistik, Restprogramm, Punkte und Transfers in der Liga
</td>
<td width="50%" valign="top">
<a href="docs/images/screenshots/gegnerstaerke.png"><img src="docs/images/screenshots/gegnerstaerke.png" alt="Gegnerstärke"></a>
<br><b>Gegnerstärke</b><br>Die nächsten fünf Spieltage aller Vereine als Heatmap
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/screenshots/live.png"><img src="docs/images/screenshots/live.png" alt="Live"></a>
<br><b>Live</b><br>Rangliste und Punkte deiner Elf, alle 30 Sekunden aktualisiert
</td>
<td width="50%" valign="top">
<a href="docs/images/screenshots/merkliste.png"><img src="docs/images/screenshots/merkliste.png" alt="Merkliste"></a>
<br><b>Merkliste</b><br>Gemerkte Spieler mit Hinweisen zu Angeboten, Status und Marktwert
</td>
</tr>
</table>

<sub>Ein Klick auf ein Bild öffnet es in voller Größe. Die Bilder zeigen KickTrack ohne die Schriften und Logos von Kickbase, so wie es aus diesem Repository gebaut wird.</sub>

## Technischer Überblick

<p align="center">
  <img src="docs/images/kicktrack-technical-overview.svg" alt="KickTrack – technischer Überblick: Oberfläche, Rust-Backend, externe Dienste, lokaler Speicher und die Abläufe beim Laden von Daten und beim Bieten" width="100%">
</p>

Die Oberfläche holt ihre Daten über das Rust-Backend. Das Backend fragt Kickbase und FotMob ab und speichert Historie, Bilder und Anmeldung lokal. Unten zeigt die Grafik zwei typische Abläufe: Daten laden und ein Gebot abgeben. Sie ist eine SVG-Datei und lässt sich mit jedem Texteditor anpassen.

## Entwicklung

Voraussetzungen: Windows, Node.js 22 mit npm, Rust und die [Voraussetzungen für Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
npm ci
npm run tauri dev
```

### Prüfungen

```bash
npm test
npm run typecheck
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

`npm test` verwendet den eingebauten Test-Runner von Node.js und benötigt keine zusätzliche Bibliothek. Dieselben Prüfungen laufen bei jedem Push und Pull Request auf GitHub.

### Schriften und Logos selbst besorgen

Die Schriften und das Logo von Kickbase sowie die Vereinslogos sind rechtlich geschützt und **nicht Teil dieses Repositories**. Wer sie verwenden möchte, muss sie sich selbst besorgen und klären, ob er sie nutzen darf:

| Dateien | Ordner |
|---|---|
| Schriften (`.woff2`) | `src/assets/fonts/` |
| Kickbase-Logo (`kickbase-wordmark-white.svg`) | `public/branding/` |
| Vereinslogos (`<Vereins-ID>.png`) | `src/assets/teams/` |

Die genauen Dateinamen stehen in [src/assets/branding/README.md](src/assets/branding/README.md). Ohne diese Dateien lässt sich KickTrack trotzdem bauen und benutzen. Es zeigt dann Systemschriften und den Schriftzug „KickTrack“, Vereinslogos fehlen.

## Portable Windows-Version

Eine eigenständige EXE mit eingebetteter Oberfläche baut und zippt dieses Skript:

```powershell
powershell -ExecutionPolicy Bypass -File .\build-portable.ps1
```

Das Ergebnis liegt als `KickTrack-0.8.35-portable.zip` im Projektverzeichnis: entpacken und `kicktrack.exe` starten, eine Installation ist nicht nötig.

Ein direktes `cargo build --release` reicht nicht aus. Dabei kann Tauri ohne sein `custom-protocol` gebaut werden, und die App ruft dann fälschlich `localhost` auf.

## Projektstruktur

- `src/features/*`: fachlich geschnittene React-Features.
- `src/components/*`: wiederverwendbare UI-Komponenten, z. B. `DataTable`, `SideDrawer` und `PageState` für Laden, Fehler und leere Seiten.
- `src/lib/*`: kleine, projektweite Hilfen und fachliche Defaults.
- `src-tauri/src/commands/*`: Tauri-Commands und Write-Preflights.
- `src-tauri/src/kickbase/*`: Kickbase-HTTP-/Parsing-Schicht; `json.rs` liest die uneinheitlichen Felder an einer Stelle.
- `src-tauri/src/mv_prediction/*`: Marktwertprognose, Berechnung in `model.rs` ohne Datenbankzugriff.
- `src-tauri/src/portraits/*`: Spielerbilder und FotMob-Suche.
- `src-tauri/src/db/*`: SQLite-Schema, Migrationen und Persistenz.

Beim Start werden versionierte, idempotente Migrationen ausgeführt. Sie legen auch auf einer vollständig neuen Installation alle Tabellen für Marktwert-Historie, Dashboard-Snapshots, Merkliste und Prognosen an; bestehende AppData-Daten werden nicht zurückgesetzt. Bevor eine Migration eine vorhandene Datenbank ändert, legt KickTrack daneben eine Kopie `kicktrack.backup-v<Stand>.db` an und behält nur die neueste.

Kalendertage und das Marktwert-Update um 22 Uhr berechnet das Backend in `src-tauri/src/clock.rs` immer für `Europe/Berlin`.

Kickbase-spezifische Defaultregeln wie Kaderlimit und Kreditquote sind pro Runtime zentral definiert. API-Werte haben Vorrang; Defaults greifen nur, wenn Kickbase keinen Wert liefert. Die Gebotsregeln in `bid-eligibility.ts` und `bid_rules.rs` prüft jeweils derselbe Satz Beispiele in `test/bid-cases.json`.

Die verwendeten Kickbase-Endpunkte sind in [docs/kickbase-api.md](docs/kickbase-api.md) beschrieben.

## Sicherheit und Datenschutz

- **Passwort:** Beim normalen Login wird kein Passwort gespeichert. „Dauerhaft angemeldet bleiben“ ist standardmäßig aus. Nur wenn du es einschaltest, liegen die Zugangsdaten im Windows-Anmeldespeicher (Credential Manager). Abmelden entfernt sie wieder.
- **Anmeldung erneuern:** Kickbase bietet keine dokumentierte Schnittstelle zum Verlängern der Anmeldung. Mit Dauerlogin meldet sich KickTrack deshalb rechtzeitig neu an, ohne führt es zurück zum Login.
- **Gebote:** Jedes Gebot wird zweimal geprüft, zuletzt im Rust-Backend direkt vor dem Senden. Schreibende Anfragen werden nie automatisch wiederholt.
- **Daten:** Historie, Transfers und Spielerbilder liegen lokal auf deinem PC.

Sicherheitsprobleme bitte nicht als öffentliches Issue melden, sondern wie in [SECURITY.md](SECURITY.md) beschrieben. Empfohlene GitHub-Einstellungen stehen in [docs/PUBLIC_REPOSITORY_SECURITY.md](docs/PUBLIC_REPOSITORY_SECURITY.md).

## Mitarbeiten

Änderungen sollen die bestehende Architektur erhalten, klein und überprüfbar bleiben und soweit möglich mit Tests, Typecheck/Build und Rust-Checks verifiziert werden. Keine Secrets oder rohe sensible API-Payloads committen oder loggen. Weitere Regeln stehen in [AGENTS.md](AGENTS.md).
