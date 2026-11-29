# Granskning 0024 – Dockor: hur många ytor en bild rymmer

Commits `54072a0` (modulen och allt runt den) och `867c258` (guldbilder och träd) på grenen
`dockor`, inte uppskickade. Granskaren skrev ingen av koden.

Kört i en egen arbetskopia på `867c258` (`/tmp/review24`, återställd och ren). Skript, sonder och
resultat ligger i `/tmp/r24work`; `README.txt` där säger hur de körs om. Modulen byggd i
arbetskopian är byte för byte den i `target/wasm` (SHA-256 `110adb42…`), så det som är mätt
gäller den incheckade koden.

**Rekommendation.** **Merge efter 0024:1, 0024:3 och 0024:5**: ett stycke i noteringen, golvet
vid största vridning och talet 1 980 i manifestet. Inget fynd är högt. Tre är medel, och två av
dem gäller underlaget för beslutet om ABI 1.1 och avgiften per byte, inte sidan.

Det ägaren behöver veta:

1. **Siffrorna är sanna.** Nivåtabellen, 8,71 M för två dockor om 1 980 ytor och sidans egen
   räkning (1,0 under och 0,5 över i 2 910 bilder) kom ut som de står när jag mätte om dem;
   värdens avgift blev 70 % av bilden mot noteringens 71.
2. **Taket vid 1 500 ytor är sidans, inte ABI 1.0:s.** En fylld yta behöver inte kommandot
   `close`. Utan det kostar nivå 6 70–71 % i stället för 82–83 %, bilderna är desamma bildpunkt
   för bildpunkt, och två dockor om 1 980 ytor ryms (93–94 %). Noteringen nämner inte den vägen,
   och dess jämförelser utgår från 4 500 bränsle per yta där 3 900 går att nå i dag (0024:1).
3. **Bränslet är inte tiden.** Här tar ett `vy_frame` på nivå 6 0,3 ms och debiteras som 6,55.
   Rasteriseringen i mjukvara tar 7,1 ms. Lyfts taket med en lägre avgift eller en ny opkod är
   det rasteriseringen som tar emot, och den ligger över SPEC-13.2.1:s 2 ms redan på nivå 1
   (0024:2).
4. **Golvet ritas ut och in när ögat är vridet mer än 52 grader**, och tangenterna går till 60
   (0024:3).

**Vad ändrades.** En ny exempelsida, `modules/dockor`: två ledade dockor om 180–1 500 plana ytor
var i sex nivåer, ritade som fyllda `PATH`, med en rad som säger vad bilden kostade. Runt den
elva konformansfall med guldbilder och träd, ett budgettest i `vy-cli`, ett manifestutkast,
avsnittet i `docs/EXEMPEL.md` och noteringen `docs/notes/dockor.md`. I `crates/` är bara
testkod ändrad.

**Spec-id som berörs.** SPEC-5.3.3 och SPEC-12.2.4 (budgeten), SPEC-2.1.5, SPEC-6.2.2,
SPEC-10.1.1, SPEC-C.1.2 (sidan använder `PATH`; inget ändras), och genom tre nya rader i
benchen SPEC-13.1.4 och SPEC-13.2.1. `SPEC.md`, `crates/vy-abi` och `docs/ABI-1.0.md` är
orörda. `tools/spec_trace.py`: 143 av 143 (kört).

**Risk.** Är sidan fel drabbas en exempelsida. Är talen eller slutsatserna fel fattar ägaren
beslut om ABI 1.1 och om avgiften per byte på fel underlag. Det är den risken som är prövad.

**Bevis.** Eget, på `867c258`:

- **Nivåtabellen.** `conformance --stats dockor`: elva fall, avvikelse 0,000 %, träden lika.
  Bilden efter nivåvalet kostar 868 189, 1 637 083, 3 167 494, 4 262 982, 5 313 957 och
  6 548 196 bränsle, alltså tabellens sex tal. Ytor, ritade, ritsteg och kB står i de förväntade
  träden och stämmer rad för rad. Benchen räknar 956 opkoder på nivå 4, som raden säger;
  display listen är 51 420 byte där raden säger 52 kB (den avrundar uppåt). Dyraste bild:
  6 665 284 i sviten och 6 671 127 i testet.
- **Sidans räkning.** `spec_5_3_3_dockor_reckons_its_frames` kört: grönt, 2 910 bilder, som mest
  1,0 hundradelar under och 0,5 över, pausen begär ingen frame i någon av tolv körningar.
- **1 980 ytor.** Sista nivån satt till `(12, 11)`: första bilden 8 710 572 (109 %), noteringens
  tal på siffran. Runtimen skickade då sin egen `BUDGET` och nästa bild låg på nivå 5
  (5 320 616): varningen sänker nivån också när den är äkta och inte skriptad.
- **Var bränslet går.** Fyra byggen med ett steg i taget borta, nivå 6, medel av var tionde bild
  av de 150 första (hela bilden 6,63 M; noteringen 6,61 över alla 150):

  | Del | Noteringen | Mitt bygge |
  | --- | --- | --- |
  | värdens avgift | 4,68 M (71 %) | 4,66 M (70 %) |
  | bygga `PATH` | 0,55 M | 0,48 M |
  | växa ytan | 0,44 M | 0,56 M |
  | allt övrigt | 0,94 M | 0,93 M |

  De två mittersta beror på var gränsen dras; tillsammans 0,99 mot 1,04.
- **"4 500, varav 3 232".** Läst i koden: `dl_path` debiterar byten in och det listan växer med
  (`host.rs`), en `PATH` är 11 + 9n byte, en fyrhörning fem kommandon: 45 + 56 = 101 byte à 32.
  6,55 M på 1 450 ritade ytor är 4 517 per yta.
- **Sidan mot specen.** Utöver testet: 7 200 bilder i runtimen med ögat vridet 40–55° åt båda
  håll, högst 54 % på nivå 4 och inget fall föll; 220 bilder på nivå 6 vid 60°, högst 83 %.
  Inget NaN: ett tillfälligt test i modulen gick igenom varje koordinat i varje `PATH` (golvet
  med) i 21 925 bilder, vid var femte grad åt båda håll genom ett helt svaj, och alla var
  ändliga. Den största var 3,2 × 10⁸ pixlar (0024:3). Perioderna 760, 3 400, 2 600, 5 200 och
  14 000 ms delar alla `CYCLE` (räknat om). Fönstren 320 × 196, 1280 × 720 och 1920 × 1080
  ritade.
- **Bilderna.** De fem guldbilder jag ombads öppna, och `-budget`: inga sömmar mellan dockornas
  ytor, texten ryms i fältet och i raden, och sorteringsfelen som EXEMPEL nämner syns (en ljus
  flik vid den högra dockans bakre fot). Tre saker i övrigt: 0024:3, 0024:4 och 0024:6.
- Modulens 19 tester och `cargo fmt --check` i modulen: gröna. Inlagda fel: 0024:7.

Från författaren, inte omkört: clippy, `cargo test --workspace`, hela sviten (128 fall),
`tools/test_modules.sh` för de andra modulerna, GL-testet.

**Prestandagrinden.** Att `bench --compare` inte är körd räcker: ingen klientkod är ändrad, och
rader som bara finns på ena sidan jämförs inte. Men sidan lägger tre nya rader i benchen. Mätta
här (release, P50/P95): `compile.dockor` 71/99 ms mot 60, som de andra större sidorna (öppet
under M3); `compile-hit.dockor` 0,27/0,33 ms mot 1; `raster.page.dockor` 5,4/5,9 ms mot 2
(Hopp: 5,9/7,3).

**Nya beroenden.** Inga. Modulens `Cargo.lock` har `dockor`, `vy-abi` och `vy-sdk`.

**Hotbild.** Oförändrad: ingen ny import, inga capabilities, ingen ändring i klienten. En ny
opkod eller en ändrad avgift blir en egen ändring med egen hotanalys; 0024:2 säger vad den
behöver ta ställning till.

## Fynd

**0024:1 – Medel. En billigare väg inom ABI 1.0 saknas i noteringen: skicka ingen `close`.**
Varje yta skickas som `move_to`, två eller tre `line_to` och `close`. Värden fyller en öppen
bana som om den vore sluten, så `close` gör ingenting för en fyllning, men den är 9 byte in och
9 ut: 576 av ytans omkring 4 500 bränsle.
Prövat med ett bygge utan `close` för ytorna (`patches/noclose.diff`):

| | Som incheckat | Utan `close` |
| --- | --- | --- |
| nivå 6, bilden efter nivåvalet | 6,55 M (82 %) | 5,62 M (70 %) |
| nivå 6, dyraste bild | 6,67 M (83 %) | 5,72 M (71 %) |
| två dockor om 1 980 ytor | 8,71 M (109 %) | 7,47–7,50 M (93–94 %) |

Alla elva guldbilder gjorda om och jämförda bildpunkt för bildpunkt med de incheckade: det enda
som skiljer är siffrorna i raden nederst.
Jag prövade också flera ytor i en `PATH` (på varandra följande ytor i samma färg, en bana):
1 469 ritsteg blir 1 366 och bilden 0,04 M billigare, och guldbilden för nivå 1 ändras 0,157 %,
troligen för att ytor som överlappar i samma bana tar ut varandra. Den vägen ger inget utan
grövre färger.
Vad det betyder: "två om 1 980 ryms inte" är sant för sidan som den är byggd, men det är ingen
gräns i ABI 1.0. Jämförelserna under "Tre sätt att flytta taket" bör utgå från omkring 3 900
per ritad yta, inte 4 500.
En hake: ingenstans i specen står att en fyllning sluter en öppen bana. Sidan skulle luta sig
mot vad tiny-skia gör i dag (mjukvaruvägen prövad; GL-vägen går genom samma anrop, läst och inte
kört), och en annan klient kunde göra annorlunda.
**Åtgärd:** ett stycke i noteringen med talen ovan. Ägaren avgör om meningen "en fylld bana
sluts" ska in i specen, och om det går utan att röra bilaga C. Först därefter bör sidan sluta
skicka `close`; då ändras konstanterna i `Meter::cost` och alla elva träd.

**0024:2 – Medel, för ägarens beslut; inget fel i ändringen. Underlaget saknar tiden.**
Noteringen säger att bildtakten inte går att mäta härifrån. Två saker går att mäta, och de
ändrar bilden (en Linux-maskin med två kärnor, release, headless, 1280 × 800):

| Nivå | 1 | 4 | 6 |
| --- | --- | --- | --- |
| `vy_frame`, debiterat | 0,87 ms | 4,26 ms | 6,55 ms |
| `vy_frame`, klockad tid | 0,05 ms | 0,22 ms | 0,31 ms |
| rasterisering i mjukvara, P50 | 3,1 ms | 5,6 ms | 7,1 ms |

(Anropet: 9 000 bilder mot 1 000 i `vy-cli conformance`. Rasteriseringen: `bench --only
raster.page.dockor` med varje nivå först i en egen `cases.toml`; nivå 2, 3 och 5 ger 4,0, 4,2
och 6,2.)
(a) Hela anropet tar en tjugondel av vad det debiteras som. Avgiften för byten ensam, 4,68 ms på
nivå 6, är femton gånger hela anropets tid. Det stöder noteringens andra väg: 32 per byte tar
mycket mer för `dl_path` än kopian kostar. En maskin, inte referensmaskinen.
(b) Rasteriseringen är det som kostar på riktigt: omkring 2,5 ms för rummet och 3 µs per ritad
yta. Dubbelt så många ytor som nivå 6 ger, uträknat och inte mätt, 11–12 ms av bildens 16. En
lägre avgift eller en triangellista lyfter alltså det räknade taket dit där mjukvaruvägen inte
längre hinner 62,5 bilder i sekunden på en maskin som den här. GL-vägen är inte mätt för sidan.
Noteringens egna uträkningar är märkta "uträknat, inte mätt", och det stämmer. Två anmärkningar:
- *Triangellistan, "omkring 1 800, två och en halv gånger så många ytor".* Räkningen saknar
  ytans färg (4 byte in och ut) och det sidan fortfarande gör: se på två ytor per ritad, ljus
  och ordning, omkring 550. Min efterräkning (per ritad yta 10–15 byte hörn, 8–12 byte index
  och 4 byte färg, in och ut à 32, plus sidans del) ger 2 000–2 600, alltså 1,7–2,3 gånger
  dagens ytor och 1,5–1,9 gånger dagens utan `close`. Delade hörn går dessutom inte ihop
  med att sidan växer varje yta en halv pixel. Värden måste då rita grannytor utan söm, och det
  är ett nytt sätt att rasterisera, inte bara en opkod.
- *Avgiften.* 1,93 + 4,68 / 4 = 3,10 stämmer, och 32 står mycket riktigt inte i specen:
  SPEC-5.3.3 säger bara att kopiering debiteras.
"För ett fightingspel" håller: 53–66 % för två figurer om 960–1 200 ytor är mätt.
**Åtgärd:** lägg tabellen i noteringen. Mät GL-vägen och ett riktigt fönster innan ABI 1.1
beslutas; det avgör om fler ytor alls går att visa.

**0024:3 – Medel. Golvet ritas ut och in när ögat är vridet mer än omkring 52 grader.**
EXEMPEL säger "som mest sextio", och ögat svajar tolv grader till. Från 52° ligger golvets
närmaste hörn bakom ögat. `View::see` delar med avståndet utan att klippa, så hörnet hamnar
ovanför fönstret: golvets färg fyller väggen, och där golvet ska vara syns väggen med golvets
linjer. Nära gränsen blir koordinaterna dessutom mycket stora (3,2 × 10⁸ pixlar vid 45° och
svaj); värden tog emot dem, och rasteriseringen gick då från 5 till 10 % av sin budget.
Sett i fyra bilder, 1280 × 800: tolv tryck på pil vänster och tolv på pil höger, första bilden
och bilden där svajet är störst (`/tmp/r24work/roots/yaw/conformance/golden/yawL60-*.png`,
`yawR60-*.png`). Efter tio tryck är första bilden rätt. Räknat på svajet är golvet fel 8 % av
tiden vid 40°, 46 % vid 50° och 75 % vid 60°.
Inget test ser det. Modulens `the_picture_is_in_the_window` hoppar över golvet och skuggorna,
budgettestet vid 60° ser inte på bilden, och guldbilden är tagen vid 30°. Dockorna och talen
påverkas inte.
**Åtgärd:** klipp golvet mot ögats plan, eller sänk `YAW_MAX` till 35°. En guldbild vid
största vridning och svaj.

**0024:4 – Låg. Ljusa linjer tvärs över väggen där dess band möts.**
I guldbilden `dockor-960x640@1.5-turned.png` är raderna 211 och 364 färgade (70, 74, 85) och
(72, 75, 88) över hela bredden, mellan band i (22, 26, 38), (27, 32, 46) och (33, 39, 55).
Bandens kanter ligger vid 22 och 38 % av höjden, och när det inte är en hel bildpunkt täcker
inget band raden helt. Samma linjer i 1280 × 720 (raderna 158 och 273), 1920 × 1080 (237 och
410) och 320 × 196 (74), som jag ritade själv. Guldbilderna i skala 1 har höjderna 600 och 800,
där det går jämnt ut.
**Åtgärd:** låt varje band gå ned till fönstrets underkant, eller lägg kanterna på hela
bildpunkter.

**0024:5 – Låg (text), men före merge. Talet 1 980 står kvar på fyra ställen.**
`conformance/manifests/dockor.json` säger "180 till 1 980 plana ytor i sex nivåer". Det är
texten som publiceras: `tools/publish_site.sh` tar alla utkast utom Studios (läst, inte kört).
`conformance/cases.toml`: rubriken ("180 till 1 980"), fallet `-level5` ("1 500 ytor var"; det
är 1 200) och `-level6` ("tätast: 1 980"; det är 1 500). `modules/dockor/Cargo.toml`: "up to
two thousand".
**Åtgärd:** rätta de fyra.

**0024:6 – Låg. I ett fönster smalare än omkring 970 pixlar (uppskattat ur radens bredd i
trädet) säger den ritade raden inte vilken nivå som gick över.**
`dockor-800x600@1-budget.png` visar "Nivå 5 · 1 169 ritade · 63 b/s ·
budget ≈ 66 %". Orden "nivå 6 gick över budgeten" finns bara i radens långa form och i trädet,
medan EXEMPEL och fallets kommentar säger att raden säger det. Den som ser nivån sjunka får
ingen förklaring, och det är just det läget sidan är till för.
**Åtgärd:** ta med orden i mellanformen, eller säg i texten att de står i trädet.

**0024:7 – Låg. Testerna håller dockorna och räkningen; golvet och väggen håller de inte.**
34 inlagda fel (`mut.py`, `mut.out`, `cost.log`). Modulens 19 tester fäller 26, bland dem de
två om mellanslag efter ett klick (`by_keys` inte nollad vid `PointerDown`; mellanslag pausar
också när tangentbordet har satt fokus på en knapp), bortvända ytor ritade, fel ordning,
ordningen inom ett fack, ytan krympt i stället för vuxen, pausen som begär frames, ingen gräns
för ett hack, `BUDGET` som inte sänker nivån och trädet utan hela raden. Åtta överlever där:
- Fyra som syns: inget grundljus, ljuset från andra hållet, djup per del i stället för per yta,
  `GROW` 2,0. Alla elva guldbilder fäller vart och ett av dem (kört, också `GROW` 0 och 1).
  `faces_at_one_depth_keep_their_order` säger i sin kommentar att ingen kanal är under tre
  tiondelar av sin färg men prövar bara den övre gränsen.
- `DRAW_WORK`, `LOOK_WORK` och `FRAME_WORK` + 20 %. `spec_5_3_3_dockor_reckons_its_frames`,
  kört på riktigt mot varje ändrad modul, fäller `DRAW_WORK` och `BYTE` ± 20 % (2,4–3,0
  hundradelar fel mot gränsen 2,0). `LOOK_WORK` och `FRAME_WORK` ± 20 % går igenom: de flyttar
  raden mindre än en hundradel, men ändrar 1–6 av de elva träden. Testet är alltså ett riktigt
  skydd för de två tal som bär 95 % av kostnaden.
- Klockan som aldrig slår runt vid `CYCLE`: inget fäller det, och det tar 16 timmar att märka.
  Ofarligt.
**Åtgärd:** ett test som ser golvets hörn vid största vridning (0024:3), och den undre
ljusgränsen i testet som redan nämner den.

## Inte prövat

- GL-vägen: `tests/gl.rs` är inte kört, och ingen tid är mätt där.
- Ingen har sett sidan röra sig i ett fönster. Tiderna i 0024:2 är från en enda maskin; inte
  macOS, inte Windows, inte ägarens dator.
- `cargo test --workspace`, arbetsytans clippy, hela sviten och de andra modulernas grindar är
  inte körda om. Av sviten körde jag dockors elva fall.
- `spec_13_1_4_compile_time` i release är inte kört; jag körde benchens rad för samma träff.
- Passningen av `Meter::cost` mot 900 bilder är inte gjord om, bara hållen mot testet. De två
  minsta raderna i "Var bränslet går" (se på alla ytor 0,27 M; rummet och raderna 0,14 M) är
  inte skilda åt.
- Om någon befintlig guldbild redan håller att en öppen fylld bana sluts har jag inte sökt
  efter.
- Texten ryms i guldbilderna och i 320 × 196 med riktig text; övriga bredder vilar på modulens
  test mot mockens teckenbredd.
- Vad nivåbytet kostar i `vy_event`, där näten byggs, är inte mätt.
- Ingen körning över 16 timmar; `CYCLE` är bara räknat.
