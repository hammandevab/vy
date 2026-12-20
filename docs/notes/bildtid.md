# Bildtid i fönstret: var en bilds tid går på en riktig dator

Gren `bildtid`. Skrivet av byggagenten. Granskad i `docs/reviews/0025-bildtid.md`; det som står
här är läget efter rättningarna av 0025:1–0025:6, och de rättningarna är inte granskade om.

## Varför

Ägaren fotograferade Hopp på sin dator: nivå 5, `51 bilder/s · 19,5 ms · budget ≈ 60 %`. Sidan
höll sig alltså långt inom frame-budgeten (SPEC-5.3.3), som är logisk tid och densamma på varje
dator, och fick ändå inte sina 62,5 bilder i sekunden. Det som inte hann var klientens egen
ritning i fönstret, och klienten hade inget sätt att säga var tiden gick. SPEC §13 är väggtid på
en riktig maskin, och M3:s grind väntar på att den mäts på ägarens dator; här finns bara en
grafikdrivrutin i mjukvara.

## Vad som är byggt

Fönstret tar tid på varje bild det visar och lämnar den till skalet (`Shell::presented`).
`crates/vy-shell/src/pace.rs` behåller de 120 senaste och gör rader av dem. Raderna står i
devtools (F12) i en egen flik, **"Bildtid"**, den sista:

```
Bildtid i fönstret, 120 bilder
mellan bilder: medel 19,5 ms (51 bilder/s)
  P50 16,7 ms, P95 33,4 ms
rita: P50 14,9 ms, P95 17,6 ms
visa: P50 1,3 ms, P95 1,3 ms
sidan: 2120 × 1003 px
  grafikkortet ritade 118 bilder
  processorn ritade 2 bilder
rita sidan: P50 12,3 ms, P95 12,6 ms
  varav bygga instanser och banor: P50 0,3 ms
till grafikkortet: 515 kB per bild (P50)
  instanser: 1889 (P50)
  polygoner fyllda av kortet: 755 (P50)
  banor räknade av processorn: 4 (P50)
fönstret: 2560 × 1080 px, skala 1,00
skärmen: 60,0 Hz
klient: Vy 0.3.1 (0123456789ab)
raster: OpenGL 4.6 (…), the fast software path for what it
  does not draw and if it fails
```

(Talen ovan är påhittade för att visa formen; inga är mätta.)

- **mellan bilder** är tiden från att en bild visats till att nästa visats. Medeltalet är det
  en sida ser som bildtakt. Allt fönstret visar räknas, också panelens egen omritning en gång i
  sekunden och en pekare som rör sig över en knapp: talet kan därför ligga en bild i sekunden
  över sidans eget. Ett uppehåll på över en sekund är en vila; efter den börjar mätningen om.
- **rita** är huvudprocessens arbete för bilden fram till sista GL-anropet: fönstrets ram och,
  när sidan ändrats, sidan. På processorvägen ritar skalet sidan i sin egen ram, och den tiden
  ligger här.
- **visa** är buffertbytet. Klienten sätter inget bytesintervall, så drivrutinens förval
  gäller, och det är vanligen att bytet väntar på skärmen. Ett grafikkort ritar dessutom efter
  att GL-anropen har återvänt. "visa" är alltså väntan på skärmen och grafikkortets arbete
  tillsammans, och raden kan inte skilja dem åt. Ligger "mellan bilder" på skärmens takt och
  "rita" långt under den är det skärmen som sätter taket: på 60 Hz blir det 60 bilder i
  sekunden och inte de 62,5 klienten siktar på.
- **sidan** säger hur stor sidans yta är i fysiska pixlar och vem som ritade den: grafikkortet,
  eller processorn för en bild som GL-vägen inte ritar (då laddas hela bilden upp).
- **rita sidan** är hela anropet: textkörningarna, det som byggs åt grafikkortet och GL-anropen.
  "Bygga" är den del där banornas täckning rasteriseras, och det görs på processorn: en `PATH`
  ritas inte av grafikkortet i den här klienten. Raden saknas när processorn ritade allt.
- **till grafikkortet** och **instanser** är medianen över de bilder där sidan ritades.
- **polygoner fyllda av kortet** och **banor räknade av processorn** (sedan
  `docs/notes/gpu-fyllning.md`) säger vem som räknar ut kanterna på sidans banor: shadern för
  en fylld polygon, processorn för kurvor och streck, vars täckning går till kortet som en
  textur. Raden `raster:` säger om shaderns fyllning är på.
- **fönstret**, **skärmen**, **klient** och **raster** säger fönstrets storlek i fysiska
  pixlar, skärmens takt (när fönstersystemet säger den), klientens version och commit, och
  vilken väg som ritar. Commiten kommer ur `VY_BUILD_COMMIT`, som `tools/repro_env.sh` sätter
  ur `git rev-parse` (hela id:t sedan grenen `bygg-kedjan`; raden visar de tolv första tecknen);
  ett bygge med bara `cargo build` visar versionen ensam. Samma commit ger
  samma värde, så releasen är lika reproducerbar som förut (SPEC-9.7.1).

Ingen rad är längre än 60 tecken: panelen visar 65 och bryter inte rader (0025:2). Ritvägens
rad delas vid mellanslag.

Det som inte står på någon rad är sidans egen tid i sin flikprocess och väntan på nästa takt:
det är "mellan bilder" minus "rita" och "visa".

### Varför en egen flik

Första versionen lade raderna i "Display list". Den fliken listar sidans opkoder, och de ändras
i varje bild av en sida som rör sig, så hela panelen rasteriserades om för varje bild.
Granskaren mätte det: `Shell::frame` gick från 2,7 till 10,2 ms per bild i 2560 × 1440, och
13,5 MB av fönstrets ram skickades till grafikkortet igen i varje bild (0025:1). Mätningen
gjorde alltså det den mätte långsammare. I "Bildtid" ändras texten en gång på 60 bilder, och
panelen ritas om bara då och bara när den fliken visas. Att titta på talen lägger en omritning
av panelen i sekunden till dem.

Med devtools stängt kostar tidtagningen 1,6 µs per visad bild (granskarens mätning, debug).

## Hur talen ska läsas, och vad de inte säger

- **En pausad sida visar gamla tal.** Raderna görs om när bilder visas. Står sidan stilla står
  talen kvar från när den rörde sig, utan att säga det.
- **En sida som får färre än en bild i sekunden går inte att mäta här**: varje bild räknas som
  en vila.
- **Devtools tar 440 logiska pixlar av sidans bredd.** Talen gäller den smalare sidan; raden
  "sidan" säger hur stor den är.

## Vad som är känt om Hopp på ägarens skärm

Ägaren har bekräftat: klienten är releasen v0.3.0 och skärmen är 2560 × 1080.

Läst i koden (`4fb8db2`, v0.3.0): banornas täckning packas i en textur som är högst 2 048
bred. En bana som är bredare ger "a path wider than the textures", och då ritas hela bilden på
processorn och laddas upp. Hopp ritar öns ovansida som en bana, och den når ofta över hela
fönstret (`docs/notes/hopp-grafik.md`, "Fynd i klienten"), så i ett fönster över 2 048 fysiska
pixlar ritar v0.3.0 många av Hopps bilder på processorn. Hur många är inte räknat. Det är
rättat i `6b8e7ba` och `7545f39`, som finns på `github/main` men inte i någon release före
v0.3.1.

Det här är en förklaring ur koden, inte en mätning. Två saker om vad som kan pröva den:

- **Fliken "Bildtid" kan inte bekräfta den.** En klient som har fliken har också rättningen,
  så raden "processorn ritade" säger där något annat: att en bild av något annat skäl föll
  tillbaka.
- **Det som prövar den** är samma sida i samma fönster i v0.3.0 och i v0.3.1, med sidans egen
  rad jämförd (`bilder/s`). Går Hopp nivå 5 från 51 till skärmens takt var förklaringen rätt.
  Gör den inte det säger "Bildtid" i v0.3.1 var tiden går i stället.

Också efter rättningen rasteriseras banor på processorn och laddas upp som en textur i varje
bild. För Hopp och Dockor, som bara är banor, gör grafikkortet alltså lite. Hur lång tid det
tar på en riktig dator säger raden "rita sidan", och "varav bygga" säger hur mycket av den som
är banorna.

Ett bifynd från granskningen: också med devtools stängt tar `Shell::frame` 2,7 ms per bild i
2560 × 1440 på granskarens maskin (två kärnor, 2,1 GHz), fast inget i fönstrets ram ändras. Det
växer med fönstrets yta. Läst i koden efteråt, inte mätt uppdelat: för varje bild av sidan
bygger `Shell::compose` ramens ritlista, kopierar den sparade ramen (hela fönstret, 11 MB i
2560 × 1080) och nollställer sidans yta i kopian. Det är inte åtgärdat här. En rättning rör
vilka rader av ramen som skickas till grafikkortet och ska ha ett eget test. (Den finns nu:
`docs/notes/ram-i-fred.md`.)

## Tester

- `pace.rs`: raderna ur kända tider där bilderna är olika (medianer, vem som ritade, sista
  bildens yta), att bilder som processorn ritade inte får rader om instanser, att mätaren
  behåller de nyaste bilderna och glömmer vid en vila, avrundningen, och radbrytningen.
- `devtools_show_what_the_windows_frames_took` (skalet, fönster i skala 2): raderna står i
  "Bildtid" och inte i "Display list"; ingen annan flik ritas om av mätaren; "Bildtid" ritas om
  en gång på 60 bilder; fönstret står i fysiska pixlar; skärmens takt, klienten och en delad
  ritvägsrad står med; ingen rad är över 60 tecken; och fliken säger till när fönstret inte
  har visat någon bild.
- `tests/gl.rs`: första gången en sida komponeras ska kompositionen säga att grafikkortet
  ritade den, på en duk lika stor som sidans yta. Varje komposition prövas dessutom för att
  beskedet hänger ihop, och för att en sida ritas en gång per lista.
- Inlagda fel efter rättningarna, mot GL-testet: `compose` säger "processorn" när grafikkortet
  ritade, och `compose` säger halva bredden. Utfallet står i commit-meddelandet.

## Inte gjort, inte prövat

- Fönstrets egen tidtagning (`App::present` i `window.rs`) och anropet som frågar efter
  skärmens takt har inget test: de behöver ett fönster. Granskaren körde den förra versionen i
  ett fönster under Xvfb; den här versionen är inte körd i något fönster.
- Inget är kört på ett grafikkort. Hur "rita" och "visa" delar sig på en riktig drivrutin är
  läst, inte sett.
- Windows och macOS är byggda av CI, inte körda. På macOS finns ingen GL-väg, och raderna om
  sidan och grafikkortet saknas där.
- Ingen komposition i GL-testet är känd för att gå vägen där processorn ritar åt GL, så
  beskedet "processorn" är prövat för att hänga ihop, inte för att vara sant.
- Sidans tid i flikprocessen mäts inte för sig.
- `Shell::frame` med oförändrad ram (bifyndet ovan) är läst men inte åtgärdat och inte mätt
  uppdelat.
