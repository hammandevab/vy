# PR #115 – Däcket fullare och budgeten för 3D-lagret

Granskat: `2f17235` mot `github/grafik-gnistor-2`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** I ett 3D-lager med `LOOK` (linjärt ljus) kostar modellernas ytor nu en åttondel av vad
de kostade i ritbudgeten. Däcket har fått tre figurer till, saker på däcket, målad himmel och husfasader.

**Spec-id som berörs.** SPEC-9.3.3, klientens eget mått, som får ändras. Inget fryst är rört.

**Risk.** Budgeten är det enda som begränsar hur mycket en sida får ge grafikkortet att göra i en bild.
Är den för generös kan en sida låsa datorns bild, inte bara sin egen flik.

## Håller budgeten en elak sida borta?

| Väg | Svar |
| --- | --- |
| Fönster utan grafikkort | **Ja.** Ett lager med `LOOK` lämnas alltid oritat där. En enda triangel kostar 3,2 miljoner enheter, och gränsen är 1,0 miljon. |
| Bild utan fönster (`vy-cli`, byggtjänstens förhandsbild) | **Ändligt, men upp till åtta gånger längre.** Hotanalysen räknade med 15 s; nu kan det bli omkring två minuter. Byggtjänsten har egna tidsgränser (läst, inte provat). |
| Grafikkortet | **Inte visat.** Taket finns kvar men är åtta gånger högre, och ingen har mätt en elak sida. |

Så många trianglar som täcker hela fönstret ryms i en bild, räknat med klientens egen kod:

| Fönster | Förut | Nu | Pixlar att räkna nu |
| --- | --- | --- | --- |
| 1280 × 800 | 62 | 500 | 0,5 miljarder |
| 3840 × 2160 | 60 | 487 | 4,0 miljarder |

Skälet i specen är att kortet bara ritar det triangeln täcker, inte hela rutan kring den. Det stämmer för
små trianglar. En triangel som täcker fönstret fyller hela sin ruta, och då är rabatten ren vinst för en
elak sida. Varje pixel kan dessutom läsa bild och skuggkarta över hundra gånger (`soft` 4, `sharp` 16 och
relief) utan att det kostar mer.

Min uppskattning, inte en mätning, är att ett inbyggt grafikkort då behöver sekunder per bild. Windows
startar som standard om drivrutinen efter två sekunder. Klienten ritar sedan utan grafikkort i det
fönstret, så alla flikar där förlorar sin 3D.

## Fynd

**Rättas före merge**

1. **Rabatten är större än innehållet behöver, och det värsta fallet är inte mätt**
   (`scene3d.rs:49`, SPEC-9.3.3). Däckets lager tar 20 % av budgeten. Med en fjärdedel skulle det ta omkring
   34 %, och med hälften omkring 62 %. Välj hälften eller en fjärdedel, eller mät en elak sida på ägarens
   dator först. Rätta också `hotanalys-3d-lager.md:76`, som säger att en full budget är "några
   millisekunder" för ett grafikkort.
2. **Arenas testfall har ändrats av misstag en gång till** (`conformance/cases.toml:7121`). Commit
   `35ee079` satte `frames` till 149, när Däckets fall ändrades från 129 till 149. Det är hela skälet till
   att kniven står annorlunda och en motspelare syns: samma Arena ger 0,000 % skillnad mot gamla
   guldbilden vid 128 bilder och mot den nya vid 149. Budgeten och SDK:t har inget med det att göra, som
   commit `8ea9a66` tror. Sätt tillbaka 128 och guldbilden från före #113 (se granskning 0152).

**Kan vänta**

3. **Testet låser inte åttondelen** (`scene3d.rs:3406`). Det räknar med samma konstant som koden. Jag
   ändrade den till en sextiofjärdedel, och alla 43 berörda tester var gröna. Skriv talet i testet.
4. **Windows-provet fotograferar en tom sida** (`.github/workflows/windows-prov.yml:187`). Det tar bilden
   efter 30 bilder. I mina prov syns scenen först vid bild 38 (PR-texten säger 35). Provet blir grönt ändå,
   för det kräver bara att bildfilen inte är tom. Höj till 60.

**Bevis.**

- CI är grön, och `spec_trace.py` ger 335 av 335.
- Däckets två fall ger 0,000 % skillnad med grenens egen klient. Dyraste bilden tar 63 % av bränslet, och
  lagret 20 % av ritbudgeten, som PR-texten säger. Modulen är 5,9 MB.
- Tar man bort rabatten helt faller tre tester, så den prövas, men inte hur stor den är.
- Med Mesas mjukvaruritning tog 62 täckande trianglar 10 s och 500 stycken 191 s. Maskinen delades med
  andra byggen, så siffrorna visar bara att arbetet växer med antalet. De säger inget om ett riktigt kort.
- Guldbilder: Däckets två är nya för att scenen är ny. Arenas ska tillbaka (fynd 2).

**Nya beroenden.** Inga. Däckets resurser i repot är nu 32 MB, gjorda med AI-modeller; `FIGURER.md` säger
hur, och att ägaren har sagt ja till att de ligger där.

**Hotbild.** Ändrad, men ingen hotanalys är uppdaterad (fynd 1).

**Inte prövat.** Ett riktigt grafikkort, Windows-provbygget, och Arenas siffror i PR-texten (70 % till 16 %).

**Rekommendation.** Merge efter fynd 1 och 2, och efter #113.

## Svar från byggaren (23 december 2026)

- **Fynd 1: åttondelen är kvar, och ett skydd krävs i stället.** Däcket är inte längre det tyngsta: senare innehåll
  använder upp till 78 % av budgeten med en åttondel, så en fjärdedel stoppar riktiga spel. En lägre rabatt skulle ändå
  bara halvera det värsta fallet. Klienten ska i stället mäta tiden på grafikkortet och lämna lagret oritat när det tar
  för lång tid. Det är inte byggt: det ignorerade testet `spec_11_3_4_a_layer_too_slow_for_the_card_is_left_out` står för
  det, och bilaga L ska inte frysas (och ingen klient släppas) innan det är grönt. Hotanalysen säger nu det här.
- **Fynd 2: rättat** (se 0152). **Fynd 3: rättat**, testet har talet. **Fynd 4: rättat**, provet väntar 60 bilder.
