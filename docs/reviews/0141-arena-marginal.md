# Granskning 0141 – arena: marginal för tornfallet (Arena 35)

Granskat: `58b445c` (sidan och `src/tests35.rs`) och `f6d18bb` (`docs/notes/arena-35.md`) på
grenen `arena-marginal`, ovanpå `0e0b96a` (origin/main). Jag skrev inte koden. Mina mutanter och
mitt extra test kördes i en kopia utanför repot, som är borttagen.

**Dom.** Slå ihop. Cachen är en ren minnesbank för en ren funktion, och nyckeln täcker allt som
gången beror av. Svagheten är testerna: tre av nyckelns fyra delar kan tas bort utan att något
test blir rött (fynd 2).

**Vad ändrades.** `Client::course_body` gick varje figurs bana från banans början, flera gånger i
varje bild. Nu sparar den var banan var vid de sex senaste ögonblick som efterfrågats. Nyckeln är
kartan, vilka delar av kartan som är borta och hela banan. Ett nytt anrop går vidare från det
senaste sparade ögonblicket vid eller före det som efterfrågas.

**Spec-id som berörs.** SPEC-5.3.3 och SPEC-12.2.4 (budgeten per bild), SPEC-2.1.5
(determinism). Inget fryst är rört, och regler och rumsmodul är oförändrade.

**Risk.** Fel nyckel ger en figur på fel plats, och då skiljer sig sidan från rummet. Det skulle
synas som fel guldbilder eller som figurer som hoppar.

**Bevis.**

- Sidans tester: 365 gröna och 2 ignorerade. Reglernas tester (`-p arena-rules`): 534 gröna och 6
  ignorerade. Båda talen är desamma som i noteringen.
- `cargo fmt --all --check` och clippy för wasm32 med `-D warnings` går igenom. Jag tvingade clippy
  att granska sidan på nytt.
- `tools/build_modules.sh arena` vid HEAD ger samma byte som i arbetskopian: `arena.wasm` är
  7 353 753 byte (taket är 7 400 000) och rumsmodulen 1 241 739.
- 120 Arenafall, varav 112 har ett rum, som noteringen säger.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Fynd

**1 (godkänt). Nyckeln är fullständig, och att dela gången ger samma resultat.**

- Det gamla uttrycket beror bara av kartans nummer, `gone()`, banan och tidpunkten. `gone()` är
  rummets `gone`, eller kartans obyggda delar innan sidan är live. Banan består av start, kropp,
  vilja och `blocks`, och `Course` jämförs fält för fält. En ny bana med samma väg men en annan
  starttid ger därför en ny nyckel.
- De andra figurerna kommer bara in genom `blocks`, som fasta lådor. Vädret, lagen, fordonen och
  platserna i Racet kommer inte in alls. Det finns ingen slump i gången.
- `Ground::walk` är `Ground::step` en ms i taget, och `run` hoppar bara över steg som är exakta.
  Rummet går redan banor i bitar (`anchor`, `run_end`), så antagandet att man kan dela gången är
  inte nytt. Det hålls av reglernas befintliga test "runs are steps" och av det nya
  `the_walk_is_the_same_however_it_is_cut`.
- Återuppståndelse, ett nytt svar, en ny karta och en del som går sönder byter nyckeln. En klocka
  som går bakåt tar det senaste ögonblicket som är tidigare, eller banans början. Ett hopp framåt,
  också när en dold flik visas igen, kostar högst det gamla priset.
- Display list är oförändrad. Bara bränslet beror av vilka anrop som gjorts före, och de anropen
  är själva bestämda av indata.

**2 (liten, bör rättas). Testerna låser inte nyckeln.** Mutanter i kopian:

- Utan `gone` i nyckeln: alla 365 gröna.
- Banan jämförd utan sin starttid: alla gröna.
- Utan karta i nyckeln: alla gröna.
- Ingen nyckel alls: tre äldre tester blir röda (`review_0089`, `tests14`, `tests24`).

`a_course_walked_on_is_the_course_walked_whole` byter aldrig svar, karta eller `gone` i samma
`Client`. Jag skrev ett test som först fyller cachen i alla 112 fall och sedan gör en av tre
ändringar: vänder `gone`, flyttar varje banas start 250 ms eller byter karta. Därefter jämför det
med gången från början. Testet är grönt på commiten. Mot de tre mutanterna ger det 2, 1 375 och
1 813 felaktiga positioner. Att `gone` ger så få beror på att rummet ger alla en ny bana när något
går sönder, men nyckeln behövs ändå.

Rättning: lägg ett sådant test i `tests35.rs`, omkring 40 rader. Annars märks det inte om någon
senare snävar in nyckeln för att spara bränsle.

**3 (godkänt). Minnet har ett tak.**

- Vektorn växer en gång till `SLOTS` (12), aldrig mer, eftersom `world.fig` har 12 platser. Varje
  plats tar omkring 360 byte, så allt tar ungefär 4–5 KB.
- När en figur går stannar dess plats kvar tills en annan bana kommer in. Det gamla lämnas aldrig
  ut, eftersom nyckeln då skiljer sig.
- Sex ögonblick räcker för det vanliga mönstret: ögonblicket bilden ritar och tre före det. Om
  spelaren ändrat sin vilja flera gånger de sista 300 ms kan `walk_among` fråga om fler. Då trängs
  de äldsta ut, och svaret blir fortfarande rätt. Det har jag bara läst i koden, inte mätt.

**4 (godkänt). Noteringen stämmer med det jag kunde räkna om.** 7 951 451 och 6 299 231 av
8 000 000 är 99,4 % och 78,7 %, och 15 000 bränsle är 0,19 %. 71, 9 och 40 fall blir 120.

## Det jag inte prövade

- Konformansen. Jag förlitar mig på byggarens körning för procenten per fall, att 120 av 120 går
  igenom och att ingen guldbild ändrades.
- Talet 31 334 ms för den första bilden. Testet kräver bara mer än 20 000.
- Hur cachen beter sig i ett riktigt fönster med en flik som döljs. Det har jag bara läst i
  koden.

## Rekommendation

Slå ihop. Ta testet i fynd 2 i nästa commit som rör Arenas sida.

## Efter rättningen

Granskat: `f6cc4a7`, som bara ändrar `tests35.rs`. Sidans tester ger 366 gröna och 2 ignorerade.
fmt och clippy för wasm32 med `-D warnings` går igenom.

- **Fynd 2, rättat.** Det nya testet heter `what_is_kept_follows_the_ground_the_course_and_the_map`.
  Det kör bilder i en sekund i alla 112 fall, så att cachen fylls. Sedan vänder det `gone`,
  flyttar varje banas start 250 ms eller byter karta. Därefter frågar det efter de tio följande
  bilderna och jämför med banan gången från början. Byggaren uppger 20, 17 789 och 23 840 fel
  för de tre mutanterna.
- Jag körde om den svagaste mutanten, utan `gone` i nyckeln, i en kopia utanför repot. Testet
  föll med 20 fel, samma tal som byggaren uppger, och de tre andra testerna i `tests35` var gröna.
  Kopian är borttagen.

**Slutlig rekommendation.** Slå ihop. Inget fynd står öppet.
