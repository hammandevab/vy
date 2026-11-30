# Granskning 0027 – Fönstrets ram lämnas i fred när bara sidan rör sig

Commit `140f4c0` på grenen `ram-kopia` (förälder `3f48af8`, main), inte uppskickad. Granskaren
skrev ingen av koden.

Kört i en egen arbetskopia på `140f4c0` (`/tmp/review27`, återställd och ren). Sonder, inlagda
fel och utfall ligger i `/tmp/r27work`; `README.txt` där säger hur de körs om. Allt GL är Mesa
llvmpipe under Xvfb, på två kärnor. Inget grafikkort har sett koden, varken hos författaren
eller hos mig.

**Rekommendation.** **Merge efter 0027:1.** Jag hittade inga gamla pixlar, och jag letade.
Ändringen är rätt och vinsten är den noteringen säger. Det som ska till först är tester: tre
av de saker klienten ritar över sidan (frågan om en capability, länkadressen, markeringen) hålls
på GL-vägen bara av var sin rad i `plain_layer()`, och ingen av raderna har ett test. Alla tre
kan strykas med skalets hela testsvit och GL-testet gröna. Rättningen är test, inte kod, och
stegen finns färdiga.

Det ägaren behöver veta:

1. **Ramen är i varje steg den som komponeras från ingenting sparat.** 6 054 steg genom ett
   huvudlöst skal med sidan under ramen: markering, frågor, länkadress, devtools med vald
   opkod, sökfält, zoom, skalbyte, för litet fönster, flikar som byts, stängs, laddas om,
   navigerar, stannar och dödas, i fasta följder och i fjorton slumpade vandringar. 726 av
   stegen tog snabba vägen. 0 fel i ändringens kod.
2. **Samma bilder som föräldern, steg för steg.** Samma sonder på `3f48af8`: ramens hash,
   storlek och sidans plats är lika i alla 2 045 jämförda steg, också i de 390 där commiten
   lät ramen vara.
3. **Tre överlagringar vaktas inte av något test** (0027:1). Med villkoret för frågan struket
   står en nekad fråga kvar på skärmen, och nästa fråga ritas inte: skärmen visar frågan om
   urklipp medan knappen som gäller är "Rensa". Så är det inte i koden som den är. Men hela
   `cargo test -p vy-shell --lib` (101 tester) och GL-testet är gröna med sex av villkoren
   strukna på en gång.
4. **Talet håller.** `Presented::update_counted` svarade i varje steg det `update` svarar, och
   lika för buffertar 0–4 bilder gamla. Klienten själv under Xvfb: 325 presenteringar på
   GL-vägen, 321 med samma tal, ingen avvikelse (debug-bygget jämför ändå); kromet i
   skärmbilden är byte för byte processorvägens.
5. **Vinsten stämmer.** Författarens sond, release, Hopp nivå 5 i 2560 × 1080: `Shell::frame`
   2,89 ms i föräldern, 0,02 ms här. Fönstrets jämförelse av ramen: 0,85 ms mot 0,2 µs.
6. **Grindarna jag körde är gröna**, och `SPEC.md`, ABI, `Cargo.*`, `modules/` och `vy-render`
   är orörda (0 rader).

**Vad ändrades.** På GL-vägen ritar fönstret sidan under skalets ram, som är kromet med sidans
yta genomskinlig. `Shell::compose` byggde ändå om ramen för varje bild av sidan, och fönstret
jämförde den med den förra. Nu lämnar `compose` ramen orörd när kromets ritlista och storleken
är desamma, `plain_layer()` säger att inget ritas i eller över sidans yta, och `frame_plain`
säger att ramen redan är just det. `Shell::frame_serial` räknar kompositionerna, och
`Presented::update_counted` jämför inte en ram med samma tal som den förra. Bara
`crates/vy-shell` (tre filer) och tre noteringar ändras.

**Spec-id som berörs.** Ingen mening ändras. Prövat mot SPEC-11.3.2 (fönstrets bild är
referensens), SPEC-13.2.2 (fönstret skickar det som ändrats), SPEC-8.2.3 (frågan om en
capability), SPEC-10.2.2 (markeringen), SPEC-9.6.1 (kromet är klientens) och SPEC-12.3.1
(storlek). `tools/spec_trace.py`: 143 av 143 (kört).

**Risk.** Saknas något i `plain_layer()` ligger gamla pixlar kvar i fönstret på Windows och
Linux: något klienten ritat över sidan står kvar eller kommer inte fram. Värst är klientens
egna förtroendeytor, frågan och länkadressen. Räknar `frame_serial` fel visar fönstret gamla
rader av ramen, på båda vägarna. `vy-cli`, konformanssviten och skärmbilder kan inte ta snabba
vägen (`page_layer` är av). Ingen sandlåda, import eller capability berörs.

**Bevis.** Eget, på `140f4c0`:

- **Läst: allt som ritas på ramen.** `self.frame` skrivs bara i `compose`, på åtta ställen:
  sidan (eller hålet för den), markering, sökträffar, kontur för vald opkod, frågan, sökfältet,
  devtools-panelen, länkadressen. Jag hittade inget nionde. Villkoren i `plain_layer()` är
  samma uttryck som ritningens eller vidare. Flikar, felsidor, laddning, reservtext, zoom,
  märken och adressfältets markör står i kromets ritlista (`chrome::draw`) och går hela vägen
  när de ändras. **Frågan, sökfältet, länkadressen och markeringen står inte i listan**: för
  dem är `plain_layer()` det enda som skiljer en ny ram från en gammal. IME och fokusring
  ritas inte av skalet.
- **Läst: `frame_plain` kan inte bli inaktuell.** `frame`, `chrome_cache` och `frame_plain`
  skrivs bara i `compose`. Fulla vägen räknar upp talet och nollställer `frame_plain` först,
  har ingen tidig retur, och sätter `frame_plain` sist; en panik mitt i lämnar den nollställd.
  En ren ram innehåller inget av sidan, så snabba vägen är rätt också över flikbyte,
  omladdning och navigering när kromets lista råkar vara densamma (sett, 0027:1).
- **Sonder** (`probes.rs`; sidan under ramen, mest 900 × 600 i skala 1,5; Hopp i spel, Dockor
  som rör sig själv, `document` med länkar och minsta storlek, `chat` med fråga). Efter varje
  steg: är ramen byte för byte den som komponeras utan något sparat, och sidans plats
  densamma? Min krok ställer tillbaka cacharna efteråt, så provet nollställer inte det det
  prövar (`composited_afresh` gör det). Tolv fasta följder, 475 steg: markering med Ctrl+A
  över Hopp i spel och dragen i `document`; fråga vid start, nekad; lagringsfrågan ställd och
  nekad över sidan i spel; fråga som väntar i en annan flik; pekaren över en länk, av, ut ur
  fönstret; alla sex devtools-paneler, vald opkod, "Bildtid" som uppdateras; sökfält med
  träffar; fyra flikar varav en tom; två flikar med samma sida; omladdning sedd och osedd;
  navigering och tillbaka; `Stopped` och `Gone`; felsida; tom ritlista; en riktig
  flikprocess dödad; femton zoomsteg; elva storlekar och skalor ned till 1 × 1;
  processorvägen och tillbaka; text i adressfältet; `under_min` genom storlek, zoom och
  devtools. Dessutom par som tar ut varandra innan ramen hämtas (öppna och stäng, fråga och
  neka, zooma in och ut). Fjorton vandringar om 500 drag ur ett frö, 5 579 steg. **Summa
  6 054 steg, 726 på snabba vägen, 2 070 gånger en ren ram efteråt, 0 fel** utom tre i en
  sond som faller också i föräldern (0027:4).
- **Mot föräldern.** Samma sonder på `3f48af8` (med en krok som räknar kompositioner): sexton
  loggar, 2 045 rader med ramens storlek, hash och sidans plats, lika byte för byte.
- **Talet.** I samma steg: två ramar med samma tal hade aldrig olika hash; `update_counted`
  och `update` gav samma yta; `stale` gav samma svar för ålder 0–4 (historiken är 3). Läst:
  `leave_gpu` byter ut `Presented`, så talet följer inte med till processorvägen; en ny
  storlek jämförs aldrig bort (storleken prövas, och felet "pröva inte storleken" fälls); på
  processorvägen har varje bild av sidan nytt tal (sett: 200 presenteringar, 0 med samma).
  `debug_assert!` är rimlig: i debug är den den gamla jämförelsen, på GL-vägen fångas den av
  `guarded`, och enhetstestet fäller samma fel utan den (kört).
- **Klienten själv under Xvfb** (debug, tillfällig räknare, ingen inmatning). GL-vägen med
  Dockor: 325 presenteringar genom `gpu::present`, 321 med samma tal, ingen "GL failed".
  Processorvägen (`VY_NO_GL`) genom `App::present`: bilden rätt. Kromet i de två skärmbilderna
  (1024 × 78): 0 pixlar skiljer.
- **Mätt om, release, 2560 × 1080, 150 bilder, P50:**

  | | `3f48af8` | `140f4c0` |
  | --- | --- | --- |
  | `Shell::frame`, författarens sond (Hopp nivå 5, GL mellan bilderna) | 2,89 ms | 0,02 ms |
  | `Shell::frame`, min sond utan GL (Hopp nivå 5 / Dockor) | 1,38 / 1,41 ms | 0,009 / 0,008 ms |
  | fönstrets jämförelse av ramen för en bild av sidan | 0,85 ms | 0,16–0,22 µs |

  Två körningar av författarens sond och tre av min på vardera. På commiten komponeras 1 av
  150 bilder, i föräldern 150; `update` på samma ram tar här 0,83 ms, som förut.
- **Inlagda fel:** 28, ett i taget, och fyra hopslagna (0027:1, 0027:2;
  `mutants/summary-clean.txt`).
- **Orört:** `git diff 3f48af8 140f4c0` över `SPEC.md`, `crates/vy-abi`, `docs/ABI-1.0.md`,
  `Cargo.toml`, `Cargo.lock`, `modules/`, `crates/vy-render`: 0 rader.
- **Grindar jag körde om:** `cargo fmt --all --check`; `spec_trace.py`; `cargo test -p vy-shell
  --lib` (101 gröna, 1 ignorerad, 97 s); GL-testet (grönt på 108 s; `window`: 1 997 550
  krompixlar byte för byte, sidytan 0,310 % över 2 nivåer, störst 22); clippy för `vy-shell`
  med alla mål, med och utan `gl`. Klienten i release: 24 725 056 byte (taket 25 000 000).

Från författaren, inte omkört: `cargo test --workspace` (498 tester), modulernas grindar och
konformanssvitens 128 fall.

**Prestandagrinden.** `bench --compare` är inte körd, varken av författaren eller av mig, och
commit-meddelandet nämner den inte (0027:3). Läst: benchen går genom det huvudlösa skalet på
processorvägen, där ändringen lägger till en jämförelse av kromets ritlista (några kB) och två
anrop som svarar "nej" på första villkoret.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import och ingen ny väg för en sidas data: `plain_layer()` läser bara
skalets eget tillstånd. Men villkoren där bär nu klientens förtroendeytor på GL-vägen
(0027:1). En flik som skickar en tom ritlista eller påstår sig ha en länk över hela sidan
(provat genom att mata skalet med flikens meddelanden) ger rätt ram.

## Fynd

**0027:1 – Medel. Frågan, länkadressen och markeringen över sidan har inget test på GL-vägen;
fyra villkor till är också ovaktade.**
Författaren säger det själv i noteringen ("lästa, inte körda"). Jag strök ett villkor i taget
och körde de fyra tester som når koden (inget annat test i `--lib` lägger sidan under ramen
eller rör `Presented`; läst), och sedan mina sonder:

| struket | författarens tester | mina sonder | vad som händer på skärmen |
| --- | --- | --- | --- |
| `hover` | gröna | fäller | länkadressen ritas inte, eller står kvar: 5 170 px, 11 220 i Hopp |
| `selection` | gröna | fäller | markeringen syns inte: 35 576 px (Ctrl+A), 8 316 (dragen) |
| `question` | gröna | fäller | nekad fråga står kvar (81 000 px); nästa fråga ritas inte |
| platsen i snabba vägen | gröna | fäller | ny flik får den stängda flikens plats: ingen sida |
| `state`, `under_min` | gröna | fäller | stannad eller för liten sida får en plats |
| tom ritlista | gröna | fäller | sidytan fel, 1 057 050 px (bara en flik som ljuger) |
| storlek och yta, båda | gröna | fäller | byte av enbart skala: ramen behåller sin storlek |
| `find`, `devtools` | fäller | – | – |

Frågan är den som spelar roll. Med villkoret struket och en fråga nekad (märket ändras inte,
så kromets lista är densamma) står den gamla frågan kvar; ställs sedan lagringsfrågan visar
skärmen "Sidan vill använda urklipp" medan "Tillåt" är "Rensa". På samma sätt står en
länkadress kvar när pekaren har lämnat länken. Ingenting av detta händer i koden som den är:
det händer den dag någon rör raden, eller lägger en nionde sak över sidan utan att lägga den
i `plain_layer()`.
Raden med platsen: två flikar, den aktiva stängs och samma sida öppnas igen. Kromets lista är
densamma, snabba vägen tas, och `self.layer` måste peka på den nya fliken. Det gör den. Utan
raden pekar platsen på en flik som inte finns, och fönstret ritar ingen sida (det sista läst).
Hela `cargo test -p vy-shell --lib` och GL-testet med `hover`, `state`, `under_min`, tom
lista, `selection`, `question` och platsen strukna samtidigt: 101 gröna, GL grönt (kört).
GL-testet kan inte heller märka något: det tar aldrig snabba vägen (0 av 21 kompositioner,
räknat), eftersom `compare_window` går över processorvägen före varje jämförelse.
Författarens test tar den 24 gånger av 54.
**Åtgärd:** lägg stegen i `a_moving_page_leaves_the_frame_as_it_is` eller ett test bredvid,
med `composited_afresh` som facit: Ctrl+A och rensat; en betrodd sida med `clipboard`, frågan
nekad; `ask_clear_storage` och nekad över sidan i spel; pekaren över en länk i `document` och
av; en flik stängd och samma sida öppnad igen; en stannad sida; `resize(900, 600, 2.0)`.
Stegen finns i `probes.rs` (`r27_selection`, `r27_question`, `r27_hover`, `r27_states`,
`r27_zoom_and_size`) och fäller felen ovan. Gärna också: låt snabba vägen i debug-byggen
komponera hela vägen till en kopia och jämföra, som `update_counted` gör; då vaktar varje
test som lägger sidan under ramen en nionde överlagring.

**0027:2 – Låg. Fönstrets halva är rätt men hålls löst.**
- `gpu::present` och `App::present` har inget test (författaren säger det). De måste läsa
  `frame_serial()` efter `frame()`; det gör de (läst, och kört under Xvfb), men ingenting
  håller ordningen. En metod som ger tal och ram i ett anrop tar bort frågan.
- Testets stycke "A frame recorded without a count is compared with the next" prövar inte det:
  med `self.serial = None` struket ur `update` är det grönt, för ramen det sedan ger är lik
  den registrerade. I dag anropar bara tester `update` direkt.
- Registreras talet aldrig (allt jämförs som förut) är testerna och sonderna gröna: vinsten
  kan försvinna utan att något märks. Detsamma gäller `frame_plain` som inte nollställs
  först i fulla vägen (spelar bara roll efter en panik) och de två dubbla villkoren
  (`devtools` och `layout.devtools`; storlek och yta), som täcker varandra.
**Åtgärd:** ge stycket en ram som skiljer sig (`update(&a)`, sedan `update_counted(6, &b)`
väntar en ändring). Resten är upplysning.

**0027:3 – Låg (text). Fyra saker i noteringen och commit-meddelandet.**
- "Processorvägens fönster (softbuffer) är orört och inte kört." Det är ändrat: `App::present`
  går genom `update_counted`, som commit-meddelandet säger. Kört här under Xvfb.
- "2,9–3,0 ms" gäller med GL-arbete mellan bilderna. Utan det tar kopian 1,4 ms. "30 ns" är
  här 0,16–0,22 µs i P50 (minst 35 ns). Slutsatsen är densamma.
- Prestandagrinden nämns inte bland grindarna, varken som körd eller med skäl.
- Kommentarsraden "The page area's logical size and scale…" står nu över `layer_place`; den
  hör till `page_size` (den stod fel redan förut).
**Åtgärd:** rätta meningarna.

**0027:4 – Låg. Bifynd, inte ändringens.**
Den sparade krombilden har ritlista och fysisk storlek som nyckel, inte skala. Samma logiska
och fysiska storlek i en annan skala (900 × 600 i 1,5 och sedan 1,5004) ger krom rastrerat i
den gamla skalan: 1 621 pixlar fel, i föräldern likaså (samma hash). Fönstret kan inte ge
skalet det: logisk storlek är fysisk delad med skalan. Snabba vägen ärver nyckeln.
**Åtgärd:** ingen nu; lägg skalan i nyckeln när någon ändå är där.

## Inte prövat

- **Inget grafikkort**, inget Windows, inget macOS (där går fönstret processorvägen, som
  också ändrats). Klienten under Xvfb är llvmpipe och X11.
- **Ingen inmatning i ett riktigt fönster.** Under Xvfb fick klienten inga tangenter och ingen
  pekare, så frågan, markeringen, länkadressen, sökfältet och devtools är prövade i det
  huvudlösa skalet, inte genom `gpu::present`. Att fönstret då visar rätt följer av att ram,
  plats och ändrad yta är förälderns i varje steg, och `vy-render` är orörd; det är ett
  resonemang, inte en avläst bild.
- Sonderna gick i debug och mest i 900 × 600. I release är bara mätningen körd.
- Inspelning och uppspelning, live reload, Studio och accesskit körde jag inte.
- Föräldern byggde jag bara med sondens krokar, för jämförelsen och mätningen.
- Enskilda inlagda fel gick mot de fyra tester som når koden, inte mot hela sviten; hela
  `--lib` och GL-testet gick mot sex strukna villkor på en gång.
- `cargo test --workspace`, arbetsytans clippy, modulernas grindar, konformanssviten och
  `bench --compare` körde jag inte om.
