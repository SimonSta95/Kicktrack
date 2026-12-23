# Changelog

Alle wichtigen Änderungen an KickTrack, die neueste Version zuerst.

## 0.8.35

- Prognose misst Trefferquote und Erfahrungsbereich an den letzten 1.000 echten Prognosen statt vermischt mit dem Rückblick-Test.
- Tageswerte der Liga-Manager landen auch kurz nach Mitternacht beim richtigen Tag; alle Tage und das 22-Uhr-Update richten sich fest nach deutscher Zeit statt nach der Zeitzone des PCs.
- Die Datenbank lässt pro Spieler und Tag nur noch einen Marktwert zu und wird vor jedem Umbau gesichert (`kicktrack.backup-v….db`, nur die neueste Sicherung bleibt).
- Lässt sich die Datenbank beim Start nicht öffnen, erklärt KickTrack den Grund, statt sich wortlos zu beenden.
- Verbindliche Gebotsprüfung im Backend hat eigene Tests mit denselben Beispielen wie die Oberfläche.
- Zugangsdaten und Tokens können nicht mehr versehentlich in Debug-Ausgaben landen.
- App- und Portable-Version auf 0.8.35 angehoben.

## 0.8.34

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
- README mit Vorschaubildern und neuer technischer Übersicht; Changelog in eigener Datei.
- Pakete aktualisiert und dadurch bekannte Sicherheitslücken geschlossen, unter anderem in `rustls`, `serde_json`, SQLite, Vite und React Router.
- App- und Portable-Version auf 0.8.34 angehoben.

## 0.8.33

- Gemeinsames Expected-Points-Modell für Aufstellungsplanung und Transfersimulation ergänzt; Berechnung und Statusabschläge bleiben sichtbar und testbar.
- Aufstellungsplaner mit sieben Formationen, automatischer bester Elf und manuellen positionsgleichen Wechseln ergänzt.
- Transfer-Entscheidungssimulator ergänzt: Kaufpreis, Budget, Kaderlimit, bis zu drei Verkäufe und Punkte-Effekt werden rein lesend durchgerechnet.
- Live-Spieltag-Center mit aktuellem Manager-Ranking, optionalen Beiträgen der eigenen Aufstellung und 30-Sekunden-Aktualisierung ergänzt.
- App- und Portable-Version auf 0.8.33 angehoben.

## 0.8.32

- Fair-Value-Seite mit ligaweiter Datenbasis aus allen Managerkadern und dem Transfermarkt ergänzt; die Kaderabfragen laufen begrenzt parallel und Teilausfälle werden sichtbar ausgewiesen.
- Positionsabhängige Fair-Value-Kurven, logarithmisches Marktwert-/Punkte-Diagramm, ±25-%-Bewertung sowie Positions-, Markt-, Kader- und Fitnessfilter ergänzt.
- Vollbild-Player-Detail um Marktwert-Tagesänderungen, Zeitraumstatistik und Transfers anderer Spieler erweitert.
- App-Version dauerhaft in der Seitenleiste sichtbar gemacht.

## 0.8.31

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

## 0.8.30

- Datenbank-Persistenz entlang klarer Verantwortlichkeiten in `db/migrations.rs`, `db/portraits.rs` und `db/transfers.rs` aufgeteilt; `db/mod.rs` bleibt der schlanke Einstieg für gemeinsame Stammdaten und Refresh-Snapshots.
- Debug-Ausgaben im Rust-Backend über ein gemeinsames Debug-Makro geführt; Debug-Logs werden nur in Debug-Builds ausgegeben.
- Frontend-Debug-/Warn-Ausgaben über `src/lib/logging.ts` vereinheitlicht und auf Development-Builds begrenzt.
- Keine neue Logging- oder Architektur-Dependency eingeführt; bestehende Contracts und Persistenzlogik bleiben unverändert.

## 0.8.28

- Player Detail: verbliebene `any`-Props und Breakdown-Items präzise typisiert.
- Business-Regeln: Default-Kaderlimit und 33-%-Kreditquote im Frontend zentralisiert; Rust-Preflight verwendet benannte Konstanten statt Magic Numbers.
- Repository-Hygiene: lokale `KickTrack-*.zip`-Artefakte werden ignoriert.
- README konsolidiert und veralteten Tauri-Template-/Duplikattext entfernt.

## 0.8.27

- Session-/Infrastrukturfehler werden nicht mehr als ausgeloggter Zustand verschluckt.
- Debug-Logging auf notwendige Metadaten reduziert.
- Kritische Gebots-/Budgetlogik mit Regressionstests abgesichert.

## 0.8.26

- Fair-Value-Referenz und Fixture Intelligence im Player Detail.
- Marktfilter für Hot, Effizient und eigene Gebote.
- Budget-Fallback bei fehlendem Kickbase-`pbaa`.

## 0.8.21–0.8.25

- Transfermarkt-Lesbarkeit, Punkte/Mio., nächster Gegner, Gebots-Sicherheitsprüfungen und Analysefunktionen schrittweise erweitert.
