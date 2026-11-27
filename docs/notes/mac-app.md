# Vy.app: klienten som Mac-program

2026-11-27, efter v0.3.0. Ingen kod i klienten är ändrad; det här är paketering, ett arbetsflöde
som startar appen på riktiga Mac-maskiner, och releasen. Commits `820af51`, `a03235f` och den
som bär den här noteringen.

## Läget före

Klienten har byggts för macOS sedan M4, och CI:s Mac-jobb kör alla tester och konformanssviten.
Men releasen hade bara en lös binär för Apple Silicon i en zip, och det enda som ritats på en
Mac var en skärmbild utan fönster (`vy-shell --screenshot`). Ingen hade öppnat ett fönster.

## Vad som är gjort

| Del | Innehåll |
| --- | --- |
| `tools/macos_app.sh` | Gör `Vy.app` av en eller två `vy-shell`: två arkitekturer blir en universell binär (`lipo`), `tools/macos/Info.plist` får versionen, ikonen görs av `tools/macos/icon-1024.png`, och paketet signeras ad hoc eller, med `MACOS_SIGN_IDENTITY`, med Developer ID och härdad körmiljö. |
| `tools/macos_smoke.sh` | Startar appen genom LaunchServices (`open`), väntar på raden klienten skriver när fönstret visas, kontrollerar att klienten och flikens process lever, kör ett AppleScript som trycker tangenter om ett sådant ges, fotograferar skärmen två gånger och ber klienten sluta. |
| `.github/workflows/macos-app.yml` | Bygger appen på Apple Silicon, startar den på en `vy://`-adress och på en paketfil, kör Intel-halvan under Rosetta, och startar sedan samma app på en Intel-Mac. Körs för hand och när Mac-paketeringen ändras. |
| `.github/workflows/release.yml` | macOS-benet bygger också klienten för Intel (`tools/build_release.sh <mål> <katalog> client`) och lägger `vy-<version>-macos-app.zip` bland releasens filer, med egen rad i `SHA256SUMS`. |
| `docs/MAC.md` | Hämta, första starten, vad som skiljer på Mac, vad som är prövat. |

## Vad körningarna visade

Fyra körningar av `macos-app`: 46033991572 (`820af51`), 46041834222 (`dce0983`), 46044444972
(`70a8bc4`) och 46049745196 (`f7d91ec`). Alla gröna. Skärmbilder och loggar ligger som artefakter på körningarna.

| | Apple Silicon, macOS 26.7.2 | Intel, macOS 15.7.9 |
| --- | --- | --- |
| Startad genom LaunchServices | ja | ja |
| Klientens rad vid visat fönster | `presentation: softbuffer, damage only`, 3 band | samma, 4 band |
| Processer efter sex sekunder | klienten och `vy-shell --tab` | samma |
| Skärmbilden | fönstret med titel, flik, adressfält och sidan; "Vy" i menyraden och ikonen i Dock | samma |
| Rymd, två bilder med två sekunder emellan | skiljer sig; sidan skriver "Bildtid: 16 ms" | skiljer sig |
| Hopp med tryckta tangenter, andra körningen | "Mynt 1 av 12 · Tid 0:02 · Fall 0", figuren ur bild | "Mynt 0 av 12 · Tid 0:02 · Fall 1", figuren åter vid flaggan |
| Slutar på SIGTERM | ja | ja |
| Intel-halvan under Rosetta, `--screenshot` | ja | |

Tangenterna trycks av `osascript` genom System Events, som GitHubs maskiner tillåter. Det visar
att ett tangenttryck på en Mac når en sida: mellanslag startade spelet, och W, som sidan läser
som hållen tangent varje frame, fick figuren att springa. Samma skript gav två olika spel på de
två maskinerna (raden ovan), eftersom väntetiderna i ett skript inte är exakta och hoppet var
ett kort tryck med liten marginal; meddelandet i `6c008f9` säger fel om Intel-maskinen. I den
körningen hölls W dessutom för länge. Skriptet är
ändrat i två steg. Först (`6c008f9`) släpps W i luften: i tredje körningen (46044444972) stod
figuren på första plattformen på båda maskinerna, "Mynt 1 av 12 · Tid 0:02 · Fall 0". Sedan,
efter granskning 0020:6, hålls mellanslag för det fulla hoppet, som har marginal oavsett hur
väntetiderna faller ut: i fjärde körningen stod figuren på första plattformen på båda
maskinerna, "Mynt 1 av 12 · Fall 0", på Intel från en paketfil i begränsat läge.

Startprovet bedömer inte att sidan laddats (0020:7); arbetsflödet kräver därför att servern
svarar före starten och att dess logg har klientens hämtning av varje sida och modul.

En sida från en paketfil visas i begränsat läge, som väntat utan utgivare att lita på; sidan
från `vy://localhost` visas utan markering.

Generalrepetitionen av releasen (46041918059, `dry_run`) byggde `vy-0.3.0-macos-app.zip`
(15,5 MB) och skrev dess rad i `SHA256SUMS`. Inget publicerades.

## Storlek

Den universella binären är 35,2 MB: 15,7 MB för Apple Silicon och 19,4 MB för Intel. SPEC-12.3.1
gäller klienten, och var och en av de två ligger under 25 MB; releasen fäller Intel-halvan på
samma gräns som den andra.

## Inte gjort

- **`vy://`-länkar från en webbläsare.** Appen anmäler inget adresschema. `winit` lämnar inte
  ifrån sig den Apple-händelse som bär adressen, så klienten kan inte ta emot den utan egen kod
  mot AppKit. Ett schema som bara startar appen vore sämre än inget.
- **Developer ID och notarisering.** Stegen finns i `release.yml` och i `tools/macos_app.sh`,
  men de har aldrig körts: de kräver ägarens Apple Developer-konto (`docs/RELEASING.md`). Tills
  dess frågar Gatekeeper vid första starten.
- **Det en människa ser.** Retina-skärm, pekplatta, IME, urklipp, VoiceOver, kortkommandon med
  Cmd och text i fält är inte prövade på en Mac. Koden för dem är densamma som på de andra
  plattformarna och går genom `winit`, `arboard` och `accesskit`.
- **OpenGL.** Klienten ritar med mjukvara på Mac, som förut.
- **En skivavbild (`.dmg`)** och automatisk uppdatering.
