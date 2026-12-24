# PR #113 – Grafik steg 2 och 3: gnistor och band, ritstilen, och Däcket tecknat

Granskat: `d5c329f` mot `github/grafik-hud-2`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En sida kan nu lägga gnistor (`dl_sparks`), band (`dl_trail`) och en ritstil med
platta toner och tuschlinjer (`dl_toon`) i 3D-lagret. `vy-dev import` delar stora modeller så att de
laddas upp en del per bild, och Däcket är omgjort med tecknade figurer.

**Spec-id som berörs.** Nya: SPEC-L.4.1–L.7.4. Ändrade: SPEC-9.3.3, 9.3.4, 11.3.3 och L.2.3. Inget
fryst är rört, och `docs/SPEC-fryst.txt` är orörd.

**Risk.** En elak sida skulle kunna få klienten att läsa fel minne, krascha eller arbeta för länge.
Jag hittade ingen väg till de två första. Arbetet har ett tak, men det är högre än hotanalysen säger
(fynd 5).

## Den öppna frågan: Arenas fjärilsflipp

**Orsaken är hittad. Varken Arena, SDK:t eller klienten har ändrats, bara testfallet.** Commit
`c4f8e34` ändrade `frames = 128` till `129` i Arenas fall (`conformance/cases.toml`, rad 7121), troligen
genom en sök-och-ersätt som var menad för Däcket. Bilden tas alltså en bild senare, mitt i knivens varv.

| Arena byggd med | 128 bilder, mot gamla guldbilden | 129 bilder, mot gamla | 129 bilder, mot nya |
| --- | --- | --- | --- |
| SDK:t före grafikgrenarna | 0,000 % | 3,721 % | 0,000 % |
| grafikens SDK | 0,000 % | 3,721 % | 0,000 % |

Det är varken en avrundning eller ett fel som ändrar en släppt sida. Diffen lägger bara till i SDK:t:
ingen befintlig kodrad utanför testerna är ändrad. Förklaringen i commit `fd379ac`, att modellerna
skiljer sig, stämmer inte. PR-texten nämner inte att Arenas bild byttes.

## Fynd

**Rättas före merge**

1. **Arenas testfall och guldbild är ändrade av misstag** (`conformance/cases.toml:7121`). Sätt
   tillbaka `frames = 128` och den gamla guldbilden. `tools/arena_cases.py` räknar också fram 128.

**Rättas innan bilaga L fryses**

2. **Tuschlinjer syns genom det som står framför** (SPEC-L.7.3 och L.7.4, `scene3d.rs:2094`). Jag
   ställde en helt täckande yta framför en figur. Är ytan en vanlig modell göms linjen. Är den en
   `olyst` modell, glas eller en gnista ritas figurens kontur rakt igenom. Koden gör som specen säger,
   så det är regeln som behöver ett beslut. Det syns i Däckets guldbild, där magikerns linjer ligger
   ovanpå eldklotet.
3. **Två meningar i specen är ofullständiga.** SPEC-9.3.4 säger inte vad `dl_toon` kostar. SPEC-11.3.3
   räknar upp reglerna som bilden mäts mot men saknar L.7, fast L.7 hänvisar dit.

**Kan vänta**

4. **Linjereglerna prövas svagt.** Jag tog bort linjen vid veck, tog bort linjen vid djuphopp mellan två
   ytor och flyttade jämna bredder åt fel håll (`scene3d.rs:2233–2241`). Alla tre gångerna var
   `vy-render`s 20 berörda tester gröna. Jag prövade inte om guldbilden eller GL-testet fångar felen.
5. **Hotanalysen räknar för lågt** (`hotanalys-gnistor-och-band.md:66`). Den lovar högst en miljon hörn.
   Grafikkortets väg gör tre hörn per triangel (`gl3d.rs:1792`), så den största listan ger 107 MB per
   bild och omkring 60 ms i en efterbildning av slingan. Listan är 10 MB och ryms inte i en vanlig sidas
   budget. Det krävs alltså en övertagen flikprocess.

**Bevis.**

- CI är grön, och `spec_trace.py` ger 335 av 335.
- Däckets två fall ger 0,000 % skillnad med grenens egen klient. Dyraste bilden tar 61 % av bränslet, och
  lagret 93 % av ritbudgeten, som PR-texten säger.
- GL-testet är grönt (Mesa, utan riktigt grafikkort): högst 0,008 % avvikande pixlar för gnistor och band
  och 0,000 % för ritstilen.
- 35 listor med de största tillåtna talen gav ingen krasch och samma bild två gånger.
- Två andra avsiktliga fel, i gränsen för antalet gnistor och i deras kostnad, fångades av testerna.
- Guldbilder: Däckets två är nya för att scenen är ny. Arenas ska tillbaka (fynd 1).

**Nya beroenden.** Inga.

**Hotbild.** Tre nya importer: `hotanalys-gnistor-och-band.md` och `hotanalys-ritstil.md`. De stämmer med
koden utom i fynd 5, och den andra nämner inte fynd 2.

**Inte prövat.** Ett riktigt grafikkort, WebGL 2 i en webbläsare, och Windows-provbygget.

**Rekommendation.** Merge efter fynd 1.

## Svar från byggaren (23 december 2026)

- **Fynd 1: rättat.** `frames` är 128 igen och guldbilden den gamla. Fallet ger 0,000 % med dagens SDK. Förklaringarna i
  `fd379ac` och `8ea9a66` var fel: bilden ändrades för att fallet av misstag kördes en bild längre.
- **Fynd 2: rättat.** Linjerna ritas nu in i lagret före det som är `olyst` eller genomskinligt, på sin kants djup
  (SPEC-L.7.4). Det som står framför täcker dem, och eld, rök och ljus lägger sig över dem. En linje som inget täcker är
  exakt som förut. Testet `spec_l_7_4_a_line_stands_where_its_edge_does`, och ett nytt fall mot grafikkortets väg: 0,002 %
  av pixlarna skiljer. Elva guldbilder är nya, för Däcket, Djupet, Hamnen och Ängen: skillnaden ligger bara där en kontur
  förut syntes genom ljus.
- **Fynd 3: rättat.** SPEC-9.3.4 säger vad varje opkod i lagret kostar och SPEC-11.3.3 nämner L.7. När meningen skrevs
  visade det sig att `dl_water` inte debiterades för sina trianglar. Det gör den nu (`spec_9_3_4_what_water_is_charged`).
- **Fynd 4: kvar.** **Fynd 5: rättat** i hotanalysen.
