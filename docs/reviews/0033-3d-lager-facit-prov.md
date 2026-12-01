# PR #33 – docs/tools: förslaget till ett 3D-lager, facit och 3D-provet

Commits `d818730` och `6970c0d`. Granskaren skrev ingen av koden. Allt är kört i en egen arbetskopia
på `6970c0d` (`/tmp/review33`, ren efteråt och borttagen). Sonder och bilder ligger i `/tmp/r33work`,
skripten i `/tmp/r33scripts`.

**Vad ändrades.** `docs/3d-lager/README.md` beskriver ett förslag till ett 3D-lager. Till det hör två
låsta facitbilder av Hopps första bana: en med Hopps kamera och en närbild. `tools/koncept3d` ritar
facit ur Hopps egen värld. Där finns också ett prov för Windows: det ritar samma scen på ett riktigt
grafikkort, jämför med facit och mäter tiden.

**Spec-id som berörs.** Inga. Dessa har 0 ändrade rader: `SPEC.md`, ABI-listningarna, arbetsytans
`Cargo`-filer, `modules/` och `conformance/`. I klienten ändras bara testkod i `vy-cli`, två filer.
Rapporten jämför med budgeten på 8 ms (SPEC-5.3.3 och 12.2.4), se fynd 2. `spec_trace`: 152 av 152.

**Risk.** Inget i klienten. Risken ligger i vad ägaren tror:
- att facit är det som "bara reglerna" ger (fynd 1);
- vad siffrorna i hans `rapport.txt` betyder (fynd 2);
- att facit fungerar som test så som det står (fynd 3 och 4).

**Bevis – det här har jag kört.**
- **Facit ritas om byte för byte.** `rendera.py` ger båda bilderna med samma SHA-256 som testet låser
  (`6f822c6f…` och `8dee6838…`). `dump.sh` ger `world.json` byte för byte, och `modules/hopp` är orörd.
  `scen.py` ger samma `scen.bin` som byggagentens.
- **Talen i README stämmer.** 106 ritningar, varav 98 kastar skugga. 755 415 trianglar och 507 153 hörn.
  Den största modellen har 65 386 hörn. Fem bilder på 1,49 MB och en figur i 14 delar.
- **Provet ritar det som `rendera.py` ritar.** Kört med `--check` under Xvfb (llvmpipe, Mesa 25.2.8)
  avslutades det med kod 0:

  | Bild | skiljer alls | mer än 8 | mer än 16 |
  | --- | --- | --- | --- |
  | `hopp.png` | 0,03 % | 0,002 % | 0,000 % |
  | `nara.png` | 0,24 % | 0,002 % | 0,001 % |

  I närbilden skiljer 2 479 punkter. Av dem skiljer 2 427 med exakt 1 av 255, på figurens sida.
- **Tidtagningen fungerar.** Jag körde provet med `--frames 3 --warmup 1`. Alla fyra mätningar
  gjordes och rapporten skrevs. Sedan visades scenen tills jag stängde provet.
- **Bygget och beroendena.** Provet bygger med `--locked`, och rustfmt och clippy (1.97) har inget att
  anmärka på. NumPy 2.5.3 finns för Python 3.12, som `ubuntu-latest` har.
- **Sonder i en kopia av `rendera.py`.** Jag ändrade en sak i taget, se fynd 1 och 4. Bakgrundsfärgen
  syns aldrig: satt till magenta ändrades 0 punkter.

**Bevis – det här har jag bara läst.**
- **Matriserna.** Provets matriser stämmer med `rendera.py`: synen, projektionen, ljuset och normalerna.
  Det gör också figurens vridning, GL-läget, bildernas inställningar, multisamplingen och läsriktningen.
- **Grafikprogrammen.** De gör regel 7–9 ordagrant.
- **Tidtagningen.**
  - Det finns en `GL_TIME_ELAPSED`-fråga per bild. Frågorna ligger efter varandra och aldrig i varandra.
  - Uppvärmningen mäts inte. Visningen i fönstret ligger utanför både frågorna och väggklockan.
  - Bilden ritas i en egen buffert. Skärmens skala (DPI) påverkar alltså inte talen.
- **Testerna.**
  - Gate-körningen i bakgrunden, som inte är min, gav `the_3d_facit_is_pinned` och
    `the_look_of_a_frame_is_measured` gröna.
  - Måttet är detsamma i `vy-cli` och i provet: andelen punkter där någon kanal skiljer mer än 16.
  - En guldbild utan fall fälls redan av konformansen. Det ignorerade testet kan alltså inte bli grönt
    av att någon kopierar facit.

**Nya beroenden.** Inga i Rust. Provet låser glow 0.17.0, glutin 0.32.3, glutin-winit 0.5.0,
winit 0.30.13, raw-window-handle 0.6.2 och png 0.18.1. Alla 196 paket i provets `Cargo.lock` finns i
arbetsytans lås med samma version. I Python är `moderngl` 5.13.0 nytt. Det behövs bara för att rita om
facit, men commit-texten motiverar det inte.

**Hotbild.** Oförändrad. Ingen ny import, och inget i klienten. Arbetsflödet har bara läsrätt, och
varje action är låst till en commit. Zip-filen är inte en Vy-klient. Den bryter alltså inte mot
regeln att ingen 1.1-klient släpps.

**Rekommendation.** **Merge efter fynd 1–3.** Alla tre rättas med text: reglerna, rapportens sista rad
med instruktionerna och README:s mening om testet.
- Rätta fynd 2 innan zip-filen går till ägaren.
- Låt `koncept3d` gå grönt en gång innan ägaren får zip-filen (fynd 9).
- Fynd 4 behövs innan gränsen på 0,5 % bestäms.
- Fynd 5 behöver ägarens ja.

## Fynd

1. **Bör rättas – Klienten gör mer än reglerna säger, och facit beror på det.** README:s rubrik är "Det
   klienten gör, och bara det". Jämförelsebilden i byggagentens arbetsmapp säger "en renderare som bara
   kan reglerna i förslaget". Men `rendera.py` och provet gör fem val som inte står någonstans. Jag
   ändrade ett i taget:
   - **Båda sidor av varje triangel ritas.** Det vanliga är att plocka bort baksidorna. Gör man det
     skiljer 6,5 % av punkterna mer än 16 i Hopps vy och 11,2 % i närbilden. Molnen blir grå, eftersom
     man ser dem inifrån. Gränsen är 0,5 %.
   - **Synfältet slutar vid 900 och börjar vid 0,3.** Med slutet vid 300 skiljer 5,7 % och 10,8 %.
     Sidan behöver veta talet: himlens kupol har radien 850 för att rymmas.
   - **Skuggkartan når ±80 enheter längs solen, och dess "upp" är världens y.** Marginalen 0,0005 i
     regel 8 är en andel av de 160 enheterna och blir alltså 0,08 enheter. Med ±400 skiljer 0,18 %.
   - **En olyst modell kastar aldrig skugga.** Regel 4 säger ändå att flaggorna gäller "var för sig".
     Därför står det 98 i README och inte 102. Om ögonen, lampan och knoppen kastar skugga skiljer 75
     och 228 punkter.
   - **De mindre storlekarna av bilderna** gör drivrutinen (`glGenerateMipmap`), på sitt eget sätt. Ett
     tidigare utkast sa "medel av 2 × 2".
   - **Inget i bilden är påhittat.** Allt kommer ur reglerna och sidans data. Men listan är inte hel.
   - **Förslag.** Skriv in de fem under "Det klienten gör". Facit behöver inte ändras.
2. **Bör rättas (före ägarens prov) – Rapporten ställer kortets tid mot 8 ms utan att säga vad 8 ms
   är.** Sista raden säger "Vy's budget for a whole frame of a page is 8 ms (SPEC-12.2.4)".
   Instruktionerna säger "Vy har 8 ms för en hel bild av en sida".
   - **8 ms är något annat.** Det är logisk tid för sidans `vy_frame`, räknad i bränsle och ritade
     bildpunkter (SPEC-5.3.3). 3D-lagret kommer ovanpå den tiden.
   - **Kortet är snabbt.** §13 mäter på en bärbar dator från 2020 med integrerad grafik. Ett RTX 2080 Ti
     är ett stationärt toppkort och flera gånger snabbare. Att kortet klarar en bild på 2 ms visar inte
     att lagret ryms i budgeten.
   - **"Frames a second" mäter något annat än Vy.** Talet räknar provets egna anrop och en `glFinish`
     var tionde bild. Vys väg genom sidan och processerna ingår inte.
   - **Förslag.** Skriv i rapporten och i instruktionerna att talet gäller det här kortet. Nämn
     referensmaskinen och jämför inte med 8 ms. Förklara vad bilderna per sekund mäter, eller ta bort
     talet.
3. **Bör rättas – Det ignorerade testet kan inte bli grönt med Hopp som Hopp är.** Regel 10 lägger
   display listen ovanpå lagret. Efter start ritar Hopp en rad överst och en rad nederst (se
   `hopp-800x600@1-jump`). Facit har ingen av dem.
   - **Raden överst är 1 256 × 40 punkter, 4,9 % av bilden.** Den ensam är tio gånger gränsen.
   - **Det finns inget fall som facit är "samma bild" som.** README säger "samma bild som
     konformansfallet med Hopp på grafiknivå 5 efter start". Men `hopp-1280x800@1-level5` visar läget
     före start, med kortet framme.
   - **Förslag.** Skriv att de två `hopp3d`-fallen ritar lagret med en tom display list, eller låt
     testet bortse från Hopps två rader. Rätta meningen om konformansfallet.
4. **Bör rättas – Gränsen 0,5 % är grov, och CI använder den där bilderna ska vara nästan lika.**
   - **Hela figuren ryms under gränsen.** Utan figuren och dess skugga skiljer Hopps vy 0,475 %. Hopps
     facitbild märker alltså inte om figuren saknas; bara närbilden gör det.
   - **En mutant passerar.** Jag tog bort figurens ögon, lampa och knopp ur provet. Det gav "Looks the
     same" i båda bilderna (0,015 % och 0,205 %) och kod 0. Utan mynten fäller närbilden provet
     (0,723 %).
   - **Under llvmpipe är skillnaden i dag 0,000 % och 0,001 %.**
   - **Förslag.** Håll provet i CI vid högst 0,01 %. Låt ägaren sätta gränsen för riktiga grafikkort när
     rapporten har kommit, och tala om för honom vad 0,5 % rymmer.
5. **Notering (ägarens ja) – Facit är omritat efter att ägaren såg bilderna.** Byggagentens arbetsmapp
   (`/tmp/koncept`) har bilderna från 15:57. Mittbilden i jämförelsebilden `jamforelse.png` är exakt
   `koncept.png`. Det committade facit skiljer sig från dem i en enda sak: färgerna avrundas till 8 bitar
   (`modeller.py:197–198`), som regel 1 kräver. De första bilderna gjorde inte det.
   - **Skillnaden syns inte.** 28 % och 31 % av punkterna skiljer, nästan alla med exakt 1 av 255. Bara
     2 och 1 punkt skiljer mer än 16.
   - **Förslag.** Skriv det i README och be ägaren om ett ja. CLAUDE.md säger att facit är "det ägaren
     har sett".
6. **Notering – Rapporten kan saknas fast jämförelsen är gjord.**
   - **Filen skrivs sent.** Utan `--check` skrivs filen först när tidtagningen är klar. Stannar provet
     under den, till exempel när drivrutinen startar om, försvinner jämförelsen också.
   - **Ett fel från `run_app` hamnar inte i filen** (`main.rs:682–685`).
   - **En scen som inte går att läsa** ger bara en rad på stderr. `.cmd`-filen fångar det med "skrev
     ingen rapport".
   - **Gamla bilder ligger kvar.** `.cmd`-filen tar bort en gammal `rapport.txt` men inte gamla
     `din-bild-*.png`.
   - **Förslag.** Skriv filen direkt efter jämförelsen och sedan efter varje mätning.
7. **Notering – Himlen är nästan Hopps toning.**
   - **Blått är 251 i stället för Hopps 255** i hela himlen. Med dimman 0,62 kan kupolen inte nå högre.
   - **Toningen följer höjden**, inte raderna i fönstret som i Hopp. Hopps sol saknas.
   - **I Hopps vy syns himlen bara i de översta tio raderna.**
   - **Förslag.** Skriv att kupolen har Hopps två himmelsfärger, så nära som dimman tillåter.
8. **Notering – Språk.**
   - `koncept_3d_lagret_ritar_facit` är ett svenskt namn i koden, och skälet i dess `ignore` är på
     svenska. Alla andra är på engelska.
   - Skripten i Python och skalet och grafikprogrammen har svenska kommentarer. Övriga skript i
     `tools/` har engelska.
   - `modeller.py:2` och `rendera.py:1` hänvisar till `REGLER.md`, som inte finns.
   - **Förslag.** Döp om testet och ändra namnet i CLAUDE.md också.
9. **Notering – Arbetsflödet har aldrig körts.** Det körs vid push till `main`. För hand kan det köras
   först när filen finns på `main`.
   - **Linux.** winit behöver X11-biblioteken från maskinens avbild: libX11, libXcursor och libXi. De
     står inte på `apt-get`-raden.
   - **Windows.** Steget godtar kod 2 och en rapport med "FAILED". Maskinen saknar OpenGL 3.3, och det
     bör då gå så här:
     - Antingen får glutin GDI:s OpenGL 1.1. Då skriver provet "FAILED: OpenGL 1.1 is not 3.3" i
       rapporten och slutar med kod 2.
     - Eller så hittar glutin ingen konfiguration. Då fångas felet, och provet skriver en rapport på
       samma sätt.
   - **`timeout` i Git Bash** bör vara GNU:s.
   - **Förslag.** Låt arbetsflödet gå grönt en gång innan ägaren får zip-filen.

## Det jag inte kunde pröva

- **Windows.** Jag har inte kört programmet, `.cmd`-filen, `timeout` i Git Bash eller maskinen utan
  OpenGL 3.3. Jag har bara läst dem och kontrollerat att `.cmd` och instruktionerna har CRLF.
- **Ett riktigt grafikkort.** Jag har inte mätt tiderna. Jag vet inte heller om drivrutinens egna
  inställningar ändrar bilden, till exempel tvingad anisotropisk filtrering.
- **GitHub Actions.**
- **Visningen efter mätningen.** Den har bara körts under Xvfb, inte visats på en skärm.

## Uppföljning

Jag har granskat rättningarna i `b889cbd` och `0c576ec`. Allt är kört i en ny arbetskopia på
`0c576ec` (`/tmp/review33b`), som var ren efteråt och nu är borttagen. Sonderna ligger i `/tmp/r33b`.

**Det här har jag kört.**
- **Facit ritas om byte för byte med de nya hashvärdena.** `rendera.py` ger `9bc97599…` och
  `bf4dc1da…`, alltså de värden testet låser. Det gäller både med och utan argument.
- **Bara bildernas mindre storlekar har ändrat facit.** Jag tog bort de två rader som skriver
  storlekarna, i en kopia av `rendera.py`. Då ritade koden på `0c576ec` det gamla facit byte för byte.
  Namnbytena till engelska ändrar alltså ingenting i bilden. Mot det gamla facit skiljer 21 % av
  punkterna i Hopps vy och 11 % i närbilden, som mest med 3 av 255.
- **moderngl skriver verkligen över drivrutinens storlekar.** Jag läste tillbaka varje storlek av de
  fem bilderna ur grafikkortet.
  - Efter `build_mipmaps()` skiljer llvmpipes egna storlekar med 1–3 från medlet av 2 × 2.
  - Efter `write(level=…)` är varje storlek, ända ned till 1 × 1, exakt medlet.
  - Provet räknar storlekarna på samma sätt i Rust och laddar upp varje storlek själv.
- **Provet ritar det nya facit.** Med `--check --limit 0.0001` under Xvfb slutade provet med kod 0.

  | Bild | skiljer alls | mer än 16 |
  | --- | --- | --- |
  | Hopps vy | 0,03 % | 0,000 % |
  | Närbilden | 0,24 % | 0,001 %, alltså 6 punkter där gränsen tillåter 102 |
- **Den skarpare gränsen fäller mutanten.** Provet utan figurens ögon, lampa och knopp slutar nu med
  kod 1 (0,015 % och 0,205 %).
- **Rapporten skrivs tidigt.**
  - Jag avbröt provet medan det visade scenen. Filen innehöll redan jämförelsen och alla fyra mätningar.
  - Med en avklippt `scen.bin` skriver provet "FAILED: the scene: …" i `rapport.txt` och slutar med
    kod 2.
- **Bilderna ägaren såg först.** README säger 41 % och 37 %, och det stämmer: 41,1 % och 37,4 % mot
  bilderna från 15:57. Nästan alla skiljer med 1–3. Bara 2 och 1 punkter skiljer mer än 16, alltså
  högst 0,0002 %.
- **Resten är grönt.**
  - `dump.sh` ger samma `world.json` som förut.
  - Provets rustfmt och clippy har inget att anmärka på, och `cargo fmt --all --check` är grön.
  - `cargo test -p vy-cli --lib koncept3d` ger två gröna tester. Det tredje,
    `the_3d_layer_draws_the_facit`, är ignorerat med ett skäl på engelska.
  - `spec_trace`: 152 av 152.

**Fynden, ett i taget.**
1. **Rättat.** Alla fem valen står nu i reglerna:
   - synfältet från 0,3 till 900;
   - att båda sidorna av en triangel ritas;
   - skuggkartans läge, att den når 80 åt varje håll och att marginalen räknas i den skalan;
   - att en olyst ritning aldrig kastar skugga;
   - de mindre storlekarna, som `(a + b + c + d + 2) / 4` ned till 1 × 1.

   Facit är omritat efter den sista regeln. Då gör inget grafikkort storlekarna på sitt eget sätt.
2. **Rättat.**
   - Rapporten jämför inte längre med 8 ms.
   - Den säger att talet gäller just det här kortet och att referensmaskinen är en bärbar dator från
     2020 med inbyggd grafik. Den säger också att det inte är bestämt hur lagrets tid ska räknas.
   - Bilderna per sekund heter nu "in this test's own loop".
   - Instruktionerna säger samma sak på svenska.
3. **Rättat.** README och testets kommentar säger att `hopp3d`-fallen ritar lagret med en tom display
   list. Meningen om ett konformansfall är borta. I stället står det vilken värld och vilken kamera
   facit visar.
4. **Rättat.** CI håller provet vid 0,01 % (`--limit 0.0001`). README och kommentarerna till båda
   konstanterna säger att 0,5 % är grovt och att hela figuren ryms under den gränsen.
5. **Rättat i texten, men ägarens ja återstår.** README säger att facit är omritat två gånger och hur
   mycket det skiljer.
   - README säger att ägaren "har fått de nya bilderna". Det kan jag inte pröva.
   - CLAUDE.md säger att facit är det ägaren har sett. Det stämmer först när han har tittat på de nya
     bilderna och sagt ja.
6. **Rättat.** Alla fyra delarna är åtgärdade:
   - rapporten skrivs direkt efter jämförelsen och efter varje mätning;
   - ett fel i händelseslingan skrivs till filen;
   - en scen som inte går att läsa ger en rapport;
   - `.cmd`-filen tar bort gamla bilder.
7. **Delvis rättat.** README beskriver nu himlen som den är, men två detaljer är fel (fynd 10).
8. **Rättat.**
   - Testet heter `the_3d_layer_draws_the_facit`, också i CLAUDE.md, och skälet är på engelska.
   - Kommentarer och namn i koden är på engelska, och `REGLER.md` nämns inte längre.
   - `tools/koncept3d/README.md` motiverar moderngl.
9. **Delvis rättat.** Linux-jobbet installerar nu X11-biblioteken. Men arbetsflödet har fortfarande
   aldrig körts.

**Nya fynd.**

10. **Notering – Två detaljer om himlen i README är fel.**
    - README säger att blått blir 251 "högst upp". Blått är 251 i hela himlen.
    - README säger att himlen "syns bara i närbilden". I Hopps vy syns kupolen i de tio översta raderna.
    - **Förslag.** Skriv "blått blir 251 i stället för 255" och "i Hopps vy bara längst upp".
11. **Notering – `rendera.py` godtar vilket namn på vyn som helst.** Närbilden heter nu `near` i
    stället för `nara`. Den som kör `rendera.py … nara` får Hopps vy utan något fel. Utan argument blir
    det rätt.
    - **Förslag.** Låt `modeller.build` stanna vid ett okänt namn.
12. **Notering – `tools/koncept3d/README.md` nämner inte `--limit`.** Den nämner bara `--frames` och
    `--warmup`.

**Rekommendation efter uppföljningen: Merge.** Två saker ska vara klara innan ägaren får zip-filen:
- `koncept3d` har gått grönt en gång (fynd 9);
- ägaren har sagt ja till det omritade facit (fynd 5).

Fynd 10–12 är noteringar.
