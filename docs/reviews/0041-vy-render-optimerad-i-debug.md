# PR #41 – bygge: vy-render optimerad också i debug

En ocommittad ändring i rot-`Cargo.toml`, mot `98d6afd`. Granskaren skrev den inte. Ingen fil i
arbetskopian är ändrad av mig; prov och kopior ligger under `/tmp`. Hela grindsviten är inte körd
här, den kör byggagenten.

**Vad ändrades.** Två rader inställning och en kommentar: vy-render, cratet som ritar bilderna,
byggs optimerat (`opt-level = 2`, kompilatorn gör koden snabbare) också i debug-bygget, det bygge
som testerna och konformansen kör. Ingen kod, ingen guldbild och inget i release-bygget ändras.
Granskning 0035 (fynd 8) föreslog just detta.

**Spec-id som berörs.** Ingen mening ändras. Grindarna i SPEC-12.2.1 och SPEC-12.2.2 körs med ett
snabbare vy-render, och testet för SPEC-11.3.2 vinner mest. SPEC-12.3.1 (25 MB) och SPEC-9.7.1
gäller release och berörs inte.

**Risk.**
- **Bilderna.** Ritade optimerad kod annorlunda skulle grindarna jämföra andra bilder än dem
  guldbilderna skrevs med, och skillnader under 0,1 % skulle inte märkas. Jag fann ingen skillnad
  alls på Linux. macOS och Windows är inte prövade.
- **Den som felsöker i vy-render.** Att stega i en debugger blir sämre där, och varje ändring i
  vy-render tar 4–10 s längre att bygga. Kontrollerna som stoppar vid räknefel är kvar.
- **Den som använder klienten.** Ingen. Release byggs som förut.

**Bevis.** Inget ignorerat test blir grönt och ingen guldbild ändras.

*Kört och sett:*
- **Kontrollerna är kvar** (debug assertions och overflow checks). Cargo bygger vy-render med
  `-C opt-level=2 -C debug-assertions=on` och uppger `overflow_checks: true`. vy-renders tester
  skriver "debug build". Det byggda biblioteket anropar paniken för heltal som slår över;
  release-biblioteket gör det inte.
- **Samma bilder.** Ett ooptimerat och ett optimerat `vy-cli` ritade om alla 160 konformansfall i
  var sin kopia av `conformance/`: 160 av 160 bilder och alla semantiska träd är lika byte för
  byte. 20 bilder av Tassar i spel likaså, också på nivå 1 och 3. En release-binär från den 2
  december (före två ändringar i vy-shell) ritade också alla 160 lika.
- **Grindkommandona.** `cargo test -p vy-render`: 88 gröna, 1 ignorerad. `vy-cli conformance` mot
  en kopia av `conformance/`: 160 ok på 262 s (grindloggen: 307 s), utskriften rad för rad som
  det ooptimerade byggets.
- **Testet** `spec_11_3_2_reference_pages_through_both_paths`: grönt på 213 s, med 1295 bildrutor,
  190 delvisa omritningar och 14 oförändrade. Byggagenten fick 202 s.
- **Tider**, samma maskin och samma session:

  | | ooptimerad | nivå 1 | nivå 2 (ändringen) | nivå 3 |
  | --- | --- | --- | --- | --- |
  | En bild av Tassar i spel, 640 × 400 | 1,80 s | 0,84 s | 0,29 s | 0,29 s |
  | Köra vy-renders 88 tester | 39 s | 30 s | 26 s | 24 s |
  | Bygga vy-render / dess testprogram, rustc ensam | 1,5 / 3,2 s | 4,2 / 9,7 s | 5,8 / 13,5 s | 6,0 / 13,9 s |

*Läst, inte kört:*
- **Inget räknar med ett långsamt vy-render.** Tidsgränserna i vy-render, vy-cli och vy-shell
  frågar efter `debug_assertions`, som är kvar, och rapporterar bara i debug som förut.
  Bildrutebudgeten (SPEC-12.2.4) räknas i bränsle och arbetsenheter, inte i tid.
  `bench --compare` vägrar rapporter som inte kommer från release. Väntetiderna på 60–120 s för
  skalets fall gäller alltid, och snabbare ritning ger dem mer marginal.
- **Release rörs inte.** `tools/build_release.sh`, `release.yml`, `macos-app.yml`,
  `windows-prov.yml`, `Dockerfile` och `publish_site.sh` bygger alla med `--release`. `fuzz/` och
  `tools/koncept3d/prov` är egna arbetsytor och får inte inställningen.
- **Flyttal.** Mjukvaruvägen har ingen `unsafe` (den finns bara i GL-filerna), ingen `mul_add`
  och inga snabba flyttalslägen. `powf` och `log2` i 3D-lagret får sina tal först i körning.

*Inte kontrollerat:*
- macOS och Windows. CI:s `platform`-jobb kör samma tester och konformans där.
- Hela grindsviten, och vad steget med testet tar efter ändringen. Före-talen är grindloggens:
  182 s före Tassar, 1774 s med Tassar och en kvarglömd kopia som jag inte har sett.
- Att release-binären är byte för byte densamma. Jag har inte byggt någon release.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny import och ingen ändrad kod; det som släpps byggs som förut.

**Rekommendation.** Merge efter fynd 1, och när byggagentens grindar är gröna. Fynd 2–4 är förslag,
och fynd 5 gäller inte den här ändringen.

## Fynd

1. **Kommentaren påstår mer än som är mätt.** Den säger att ritandet är "most of what the gates
   wait for". Grindloggen visar: körningen på `98d6afd` tog 3695 s, varav steget med testet 1774 s
   (48 %), och då låg den kvarglömda kopian med. Före Tassar tog hela sviten 1704 s. Konformansen
   vinner 15 % på ändringen. Förslag: skriv att 3D-lagret ooptimerat gjorde ett test till
   grindarnas längsta steg.
2. **Talen 1,6 s och 0,35 s håller, men går inte att mäta om ur repot.** Jag fick 1,80 s och
   0,29 s med byggagentens verktyg i `/tmp/tprobe`: skillnaden mellan 20 bilder och 1 bild i en
   körning om 120 bildrutor. PNG-kodningen ingår. Förslag: hänvisa till den här sidan i
   kommentaren, som release-profilens kommentar hänvisar till en notering.
3. **Det mesta i 2D ritas av tiny-skia, som är ooptimerat som förut.** Vinsten ligger i 3D-lagret
   (sex gånger per bild). 2D-sidorna vinner lite. Jag tog 100 stickprov med gdb ur testet efter
   ändringen, innersta funktionen i varje tråd som arbetade, 112 träffar: tiny-skia 38 %,
   vy-render 31 % (3D-lagret), kompilering av moduler 18 %, övrigt 13 %, vy-dl 0. Att börja med
   vy-render är rätt. Uppföljning, inte krav: pröva `tiny-skia` i samma tabell. Det byggs en gång
   och kostar inget per ändring. Inte mätt.
4. **Kostnaden och avstängningen står inte i kommentaren.** Tabellen ovan har kostnaden.
   `--config 'profile.dev.package.vy-render.opt-level=0'` stänger av för en körning; prövat, Cargo
   väljer då det ooptimerade bygget. Nivå 2 är rätt val: nivå 1 är tre gånger långsammare per
   bild och nivå 3 ger inget mer.
5. **Sidofynd, fanns före ändringen.** Tre guldbilder för Hopp 3D (`hopp3d-800x600@1`, `-jump` och
   `shell-hopp3d-800x600@1`) skiljer 0,014–0,027 % från vad koden ritar i dag, lika i båda
   byggena. De skrevs i `b0e251f`; `modules/hopp3d` ändrades sedan i `fc2724a`. Under gränsen
   0,1 %, så grinden är grön. Granskning 0039 körde inte pixeldiffen.

## Efter granskningen

Byggagenten, 3 december 2026.

- **Fynd 1, 2 och 4.** Rättade. Kommentaren i `Cargo.toml` säger nu att 3D-lagret ooptimerat gjorde
  ett test till grindarnas längsta steg, ger granskarens tal (1,8 s och 0,3 s per bild), hänvisar
  hit, och säger vad ändringen kostar och hur den stängs av för en körning.
- **Fynd 3, tiny-skia.** Inte gjort. Det är en egen ändring med egen mätning; den här gör det som
  behövdes för att Tassar inte ska göra grindarna en kvart längre.
- **Fynd 5, guldbilderna för Hopp 3D.** Rättat i ett eget commit. Skillnaden är en siffra i raden
  nederst: den säger hur stor del av bildrutans budget världen tar, och `fc2724a` gjorde världen
  billigare, 69 % mot 75 %. Inget annat i de tre bilderna skiljer (129, 70 och 68 bildpunkter,
  alla i den raden). Bilderna är omskrivna så att de åter är exakt vad koden ritar.
- **Den kvarglömda kopian** var mitt eget utvecklingsbygge av Tassar (`tassar-peek.wasm`), som jag
  hade lagt i `target/wasm`, där testet tar varje modul det hittar. Den är borta, och skriptet som
  bygger den lägger den numera utanför repot.
- **Vad Tassar kostade CI.** Körningen på `98d6afd` hos GitHub: jobbet `gates` tog över 75 minuter
  mot 41 förut, och `platform` på Windows lika länge. Det är skälet till ändringen.
