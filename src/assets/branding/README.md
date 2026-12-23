# Schriften und Logos

Die Schriften und das Logo von Kickbase sowie die Vereinslogos gehören ihren jeweiligen Rechteinhabern. Sie sind deshalb **nicht Teil dieses Repositories**. Wer sie verwenden möchte, muss sie sich selbst besorgen und klären, ob er sie nutzen darf.

KickTrack lässt sich auch ohne diese Dateien bauen und benutzen. Dann erscheinen Systemschriften, der Schriftzug „KickTrack“ statt des Logos und keine Vereinslogos.

## Welche Datei wohin gehört

| Datei | Verwendung |
|---|---|
| `src/assets/fonts/KBPitch-Still.woff2` | Überschriften und große Zahlen |
| `src/assets/fonts/KB_volksans_Light.woff2` | Text, Stärke 300 |
| `src/assets/fonts/KB_volksans_Regular.woff2` | Text, Stärke 400 |
| `src/assets/fonts/KB_volksans_SemiBold.woff2` | Text, Stärke 600 |
| `src/assets/fonts/KB_volksans_Bold.woff2` | Text, Stärke 700 |
| `src/assets/fonts/KB_volksans_Black.woff2` | Text, Stärke 900 |
| `public/branding/kickbase-wordmark-white.svg` | Logo in Seitenleiste und Anmeldung |
| `src/assets/teams/<Vereins-ID>.png` | Vereinslogos, benannt nach der Kickbase-ID, zum Beispiel `2.png` für den FC Bayern |

Die Namen müssen genau stimmen. Danach die App neu bauen; weitere Einstellungen sind nicht nötig.

Alle vier Ordner stehen in `.gitignore`. Git sichert diese Dateien also nicht: Lege dir eine Kopie außerhalb des Projektordners an. Beim Wechsel auf einen alten Stand, der die Dateien noch enthielt, und zurück entfernt Git sie aus dem Arbeitsordner.
