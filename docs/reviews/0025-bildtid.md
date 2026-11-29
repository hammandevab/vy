# Granskning 0025 – Bildtid: devtools visar var en bilds tid går i fönstret

Commit `ac77f5b` på grenen `bildtid`, inte uppskickad. Granskaren skrev ingen av koden.

Kört i en egen arbetskopia på `ac77f5b` (`/tmp/review25`, återställd och ren). Sonder, inlagda fel,
skärmbilder och utfall ligger i `/tmp/r25work`; `README.txt` där säger hur de körs om.

**Rekommendation.** **Merge efter 0025:1 och 0025:2**, och ett omskrivet stycke i noteringen
(0025:3). Tidtagningen är rätt. Det som ska rättas är var raderna står och hur långa de är:
annars visar ägarens nästa foto en klient som mätningen själv har gjort långsammare, med två av
talen bortklippta.

Det ägaren behöver veta:

1. **Tidtagningen är rätt, och raderna kommer fram i ett riktigt fönster.** Jag körde
   release-bygget i ett fönster (Xvfb, grafikdrivrutin i mjukvara, 1024 × 720) med Hopp i spel,
   på GL-vägen och på processorvägen. Raderna står där, och "mellan bilder" stämmer med sidans
   egen rad. Inget grafikkort har sett koden.
2. **Ingen slinga.** En pausad sida med devtools öppet på "Display list" kostade huvudprocessen
   0 hundradels sekunder CPU på 6 sekunder, på båda vägarna.
3. **Men fliken som visar talen ritas om för varje bild** (0025:1). I 2560 × 1440 är det här
   7,5 ms mer arbete per bild i huvudprocessen, och 13,5 MB av fönstrets ram skickas till
   grafikkortet igen i varje bild, utöver det sidan själv skickar (enligt `docs/EXEMPEL.md` upp
   till 5,4 MB i 1920 × 1080). Noteringen säger motsatsen.
4. **Tre rader klipps i panelen** (0025:2): talet efter "processorn", talet efter "bygga
   instanser och banor" och det mesta av "väg".
5. **Fotot kan inte bekräfta förklaringen om v0.3.0** (0025:3): en klient som har raderna har
   också rättningen.

**Vad ändrades.** Fönstret tar fyra tidpunkter kring varje bild det visar (`App::present`, båda
vägarna) och lämnar ett prov till skalet; `pace.rs` behåller de 120 senaste och gör rader av dem
en gång på 60 bilder, och skalet lägger till fönstrets storlek och ritvägen. Raderna står i
devtools flik "Display list". `GlContext::compose` säger vem som ritade sidan. Bara
`crates/vy-shell` och noteringen är rörda.

**Spec-id som berörs.** Ingen mening ändras. Raderna är till för SPEC §13 (SPEC-13.2.1 i
fönstret, M3:s öppna grind). Prövat mot SPEC-6.2.2 och SPEC-13.3.2 (vila) och SPEC-12.3.1
(storlek). Testet `spec_11_4_1_display_list_pane` är utökat. `SPEC.md`, `crates/vy-abi`,
`docs/ABI-1.0.md`, `Cargo.toml` och `Cargo.lock` är orörda (diff mot föräldern `c25c5a4`: 0
rader). `tools/spec_trace.py`: 143 av 143 (kört).

**Risk.** Är raderna fel, eller stör mätningen det den mäter, drar ägaren fel slutsats om var
tiden går, och M3:s grind vilar på de talen. Ingen sida, modul eller sandlåda berörs. Med
devtools stängt kostar ändringen 1,6 µs per visad bild (debug-bygge, alltså en övre gräns).

**Bevis.** Eget, på `ac77f5b`:

- **Tidtagningen, läst.** `since`, `draw` och `show` är det noteringen säger, på båda vägarna:
  klockan startar före `Shell::frame`; på GL-vägen tas "ritat" efter sista GL-anropet och före
  bytet, på processorvägen efter omvandlingen och före `buffer.present`. En tidig retur (ingen
  yta, storlek 0, `resize` som fallerar) ger inget prov, och nästa "mellan bilder" blir längre
  eller en vila: inget fel. Lämnas GL får bilden ett prov på processorvägen med det misslyckade
  försöket i "rita": ett prov. När processorn ritar åt GL-vägen är beskedet rätt:
  `FrameInfo::gpu` sätts på alla tre ställen i `renderer.rs`, och `upload_page` skickar hela
  bilden, bredd × höjd × 4, som raden säger. En bild där sidan inte ritades om räknas i "mellan
  bilder", "rita" och "visa" men inte bland "grafikkortet ritade N, processorn M".
- **Riktigt fönster.** Release-bygget under Xvfb med Mesa llvmpipe, Hopp nivå 3 i spel,
  tangenter och klick genom XTest. GL-vägen: `mellan bilder: medel 24,4 ms (41 bilder/s)`,
  `rita: P50 17,4`, `visa: P50 5,1`, `grafikkortet ritade 119 bilder`, `rita sidan: P50 3,4`,
  `1115 kB per bild, 704 instanser`; sidans egen rad i samma bild: 41 bilder/s · 24,2 ms.
  Processorvägen (`VY_NO_GL`): `medel 15,8 ms (63 bilder/s)`, `rita: P50 9,1`, `visa: P50 0,0`;
  sidans rad: 62 bilder/s · 16,1 ms. Rita och visa ryms i tiden mellan bilder i båda.
- **Vila.** I fönstret: punkt 2 ovan. I det huvudlösa skalet, drivet som fönstret driver det:
  efter F12 två bilder och sedan stilla; 600 påtvingade omritningar gav 10 extra, en per 60;
  efter en vila ingen.
- **Storlek.** Release-bygget i arbetskopian: 24 682 024 byte, 317 976 under taket. Föräldern
  byggde jag inte; mot de 336 000 som fanns kvar kostar ändringen omkring 18 000 byte.
- **Grindar jag körde om:** `cargo fmt --all --check`, `spec_trace.py`, de fem berörda testerna
  i `vy-shell`, GL-testet (grönt, 125 s, llvmpipe) och clippy för `vy-shell` utan GL (grön; det
  är macOS-stubbens väg).
- **Inlagda fel:** 19, varav 11 fälls (0025:6).

Från författaren, inte omkört: arbetsytans clippy, `cargo test --workspace`, modulernas grindar
och konformanssviten.

**Prestandagrinden.** Det räcker att `bench --compare` inte är körd: ingen rad i benchen går
genom fönstret, `vy-render` är orörd, och i huvudlöst läge anropas `Shell::presented` aldrig, så
raderna är tomma och guldbilderna orörda. Men 0025:1 är en kostnad i just den väg benchen inte
ser.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad: ingen import, ingen capability, och klocktiderna står bara i klientens
egen panel. Ingenting av dem når en modul.

## Fynd

**0025:1 – Hög för det ändringen är till för. Fliken som visar talen ritas om för varje bild av
sidan.**
"Display list" listar sidans opkoder, och de ändras i varje bild av en sida som rör sig. Hela
panelen byggs då om och rasteriseras i mjukvara för varje bild, och på GL-vägen skickas de
ändrade raderna av fönstrets ram, i fönstrets hela bredd, till grafikkortet igen
(`GlRaster::present`; läst). Så var det före ändringen, men ändringen lägger mätningen just där,
och noteringen säger "en omritning av panelen i sekunden … inte en per bild". Det gäller bara
de nya raderna.
Mätt i det huvudlösa skalet så som GL-vägen kör det (`set_page_layer`), Hopp nivå 5 i spel,
release, 40 bilder (två kärnor, 2,1 GHz):

| | 1280 × 800 | 2560 × 1440 |
| --- | --- | --- |
| `Shell::frame` per bild, devtools stängt (P50) | 0,6 ms | 2,7 ms |
| devtools öppet på "Logg" | 0,6 ms | 3,2 ms |
| devtools öppet på "Display list" | 2,8 ms | 10,2 ms |
| panelen rasteriserad, "Display list" / "Logg" | 40 / 0 av 40 | 40 / 0 av 40 |
| av ramen ändrat per bild, "Display list" / "Logg" | 3,5 MB / 0 | 13,5 MB / 0 |

I det riktiga fönstret, processorvägen, 1024 × 720: huvudprocessen tog 3,0–3,3 s CPU på 5 s
med "Display list" och 2,7 s med "Logg", alltså 1,3–2,0 ms per bild. På GL-vägen där drunknar
skillnaden i mjukvarudrivrutinen.
Vad det betyder: fotot visar en klient som arbetar mer per bild än samma klient utan devtools.
Allt hamnar i "rita" och "mellan bilder", inget i "rita sidan" eller "till grafikkortet".
Raderna ljuger inte, men den som läser "rita 20, rita sidan 12" tror att klienten lägger 8 ms
på annat än sidan, och det mesta av det gör den bara när någon tittar.
Bifynd, inte ändringens: också med devtools stängt tar `Shell::frame` 2,7 ms per bild i
2560 × 1440, fast inget i ramen ändras (mätt, inte uppdelat). Det växer med fönstrets yta och
är en egen ledtråd till ägarens 51 bilder/s.
**Åtgärd:** ge raderna en egen flik, eller lägg dem i "Logg", så att panelen ritas om en gång
på 60 bilder. Ett test i skalet: en sida som rör sig, fliken med raderna öppen, panelen
rasteriseras högst en gång på `REFRESH` bilder. Rätta meningen i noteringen.

**0025:2 – Medel. Tre rader klipps, bland dem två av de tal fotot är till för.**
Panelen är 440 logiska pixlar, raderna bryts inte, och 65 tecken ryms. Sett i panelen ritad i
tre fönster (skala 1 och 1,5) och i det riktiga fönstret:

```
  sidan, 2120 × 1340 px: grafikkortet ritade 118 bilder, processo
  rita sidan: P50 12,4 ms, P95 12,4, varav bygga instanser och ba
  väg: raster: OpenGL 4.6 (NVIDIA GeForce RTX 3060/PCIe/SSE2; 4.6
```

Talet efter "processorn" och talet efter "banor" syns aldrig. Det senare är det som prövar
noteringens egen förklaring, att banorna rasteriseras på processorn. Av kortets namn ryms 38
tecken. Raden börjar dessutom "väg: raster:", inte "väg: presentation: OpenGL; raster:" som i
noteringens exempel, och på processorvägen klipps den efter "the reference: d". "mellan bilder"
är 64 tecken och går in på tecknet.
**Åtgärd:** korta raderna eller dela dem, till exempel
`sidan 2120 × 1340: kortet ritade 118 bilder, processorn 2` och
`rita sidan: P50 12,4 ms, P95 12,4; bygga 9,3`. Ett test: ingen rad över 60 tecken med
värsta rimliga tal.

**0025:3 – Medel (text). Fotot kan inte säga det noteringen lovar om v0.3.0, och "rättat på
`main`" gäller inte den lokala `main`.**
Det som stämmer, läst i koden: i v0.3.0 (`4fb8db2`) är banornas textur högst 2 048 bred, en
bredare bana ger "a path wider than the textures", och `render_gl` ritar då hela bilden på
processorn och laddar upp den. Banor rasteriseras på processorn och laddas upp som en textur i
varje bild, då och nu (`build` gör en ny `PathAtlas` per bild).
Det som inte stämmer:
- Rättningen (`6b8e7ba`, `7545f39`) finns i `github/main` (`c25c5a4`, den här commitens
  förälder) men inte i den lokala `main` eller `origin/main` (`1e4d6f1`, 34 commits efter).
- En klient som har raderna har också rättningen. Raden "sidan" kommer alltså inte att säga
  "processorn" av det skälet. Det som prövar förklaringen är samma sida i samma fönster i
  v0.3.0 och i det nya bygget, sidans egen rad jämförd.
- Hopp med "Grafik 5 av 5" finns inte i v0.3.0:s källkod. Sidan på fotot är nyare än releasen,
  och vilken klient som visade den, och hur brett fönstret var, vet jag inte.
**Åtgärd:** skriv om stycket: vad ägaren ska jämföra, och att klientens version och fönstrets
bredd behövs för att förklaringen ska gälla.

**0025:4 – Låg. "visa" skiljer inte väntan på skärmen från grafikkortets arbete, och raderna
säger inte skärmens takt.**
Läst, inte kört på ett grafikkort. Klienten sätter aldrig något bytesintervall, så drivrutinens
förval gäller, vanligen att bytet väntar på skärmen. Ett grafikkort ritar efter att GL-anropen
har återvänt, så dess arbete syns i "visa" eller inte alls, aldrig i "rita". På en skärm om
60 Hz är taket då 60 bilder/s och inte 62,5. Noteringen nämner väntan men inte det andra.
(I mjukvarudrivrutinen här är det tvärtom: "rita" var 17,4 ms där sidan tog 3,4.)
**Åtgärd:** skärmens takt på raden "fönstret", och en mening i noteringen om hur "visa" läses.

**0025:5 – Låg. Fyra ställen där en rad säger något annat än läsaren tror.**
- Raderna görs bara om när bilder visas. En pausad sida visar de gamla talen utan att säga det
  (sett i fönstret: "40 bilder/s" åtta sekunder in i pausen).
- En sida som får färre än fyra bilder i sekunden visas som "1 bild … sidan vilar": varje bild
  räknas som en vila. Den långsammaste sidan är den som inte går att mäta.
- "mellan bilder" räknar allt fönstret visar, också panelens egen omritning och en pekare över
  en knapp. I fönstret: 63 bilder/s där sidan säger 62, mer än de 62,5 klienten ger.
- När processorn ritar står "varav bygga instanser och banor 0,0" och "0 instanser".
  "instanser" är sista bildens, kB är medianen.
**Åtgärd:** små; ta dem när raderna ändå skrivs om för 0025:2.

**0025:6 – Låg. Testerna håller räkningen och slingan; vem som ritade håller de inte.**
19 inlagda fel (`mut.py`, `mut.out`): 16 mot de fem testerna i skalet, 3 mot GL-testet.
- Fälls (11): P95 och medianen ett steg fel, vilans gräns, mätaren som inte töms efter en vila,
  medel över fel antal, "bygga" som P95, kort och processor omkastade i räkningen, omritning i
  varje flik, omritning med devtools stängt, omritning för varje prov (slingan), och `took`
  noll (GL-testet).
- Överlever (8): `compose` säger "processorn" när grafikkortet ritade och tvärtom (GL-testet
  prövar att beskedet hänger ihop, inte att det är sant); `compose` lämnar aldrig något besked
  (testet kräver inget); raden "väg" borta; fönstrets storlek i logiska pixlar (testet kör bara
  skala 1); mätaren glömmer den nyaste bilden i stället för den äldsta; kB, instanser och
  sidans storlek tagna ur fel bild (alla prov i testet är lika).
- `App::present` har inget test, som noteringen säger. Fönsterkörningen ovan är enda belägget.
**Åtgärd:** i GL-testet: kräv ett besked när sidan ritats, och jämför det med `info().gpu`. I
skalets test: skala 1,5 och en ritväg.

## Inte prövat

- Inget grafikkort, inget Windows, inget macOS. Fönstret kördes under Xvfb med en
  grafikdrivrutin i mjukvara: tiderna visar att raderna hänger ihop, inte vad ett grafikkort
  gör. Hur "rita" och "visa" delar sig på en riktig drivrutin är läst, inte sett.
- 0025:1 på ett grafikkort: de 13,5 MB är räknade ur ramen i det huvudlösa skalet och koden i
  `GlRaster::present`. Vad uppladdningen kostar är inte mätt.
- Fönstret i 2560 × 1440 eller i annan skala än 1 (utan fönsterhanterare blev det 1024 × 720),
  storleksändring, flera flikar, och GL som lämnas mitt i en körning.
- Föräldern i release, för att mäta ändringens byte.
- macOS-stubben är prövad genom clippy utan `gl` på Linux, inte byggd på macOS.
- Om någon komposition i GL-testet går vägen där processorn ritar åt GL.
- `cargo test --workspace`, arbetsytans clippy, modulernas grindar och konformanssviten körde
  jag inte om (disken).
