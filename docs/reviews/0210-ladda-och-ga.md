# Granskning 0210 – Ladda och gå: laddaren, reglerna och bordet

Gäller grenen `motorn-kroppen` (6b08fdd1) mot `motorn-grunden` (daa94124).
Slutligt granskad commit: **adcc0f12** (rättningarna). Fynd 1–20 nedan beskriver 6b08fdd1.

**Vad ändrades.** SDK:t laddar en sidas modeller så att varje frame håller sin budget och klienten sina 64 MiB
(`load`, `store`, `vy-cli weigh`). En ny crate, `vy-rules`, bär matematiken, bytena på tråden, en kropp som går och
rummet, och `vy_sdk::table` är sidans halva av ett rum.

**Spec-id som berörs.** Inga meningar ändras. Koden bygger på SPEC-5.3.3, SPEC-D.4.4, SPEC-D.5.2 och SPEC-G.2.2.
SPEC-11.1.1 har ett test som fälls (fynd 1). `SPEC.md`, `SPEC-fryst.txt`, `ABI-1.*.md` och `conformance/` är orörda.

**Risk.** Ett fel i `vy-rules` eller `table` finns i varje spel som byggs på dem, och drabbar dem som spelar
tillsammans: tappade tryck på knappar, förlorade framsteg, eller ett rum som en enda spelare slår ut för alla.

## Fynd

**Stoppar**

1. **Ett test i `vy-shell` fälls.** `spec_11_1_1_crate_boundaries` kräver att `vy-sdk` bara beror på `vy-abi`
   (`crates/vy-shell/src/lib.rs:397`). *Visat:* testets egen läsning av `Cargo.toml` ger `vy-abi` och `vy-rules`.
   `vy-shell` är inte kört.
2. **Svar som kommer i fel ordning tappar en order och ger samma nyhet två gånger.** Två svar från samma steg har
   samma nummer, och det äldre tas emot efter det nyare (`room.rs:495`). Webbvisningen skickar frågor samtidigt, så det
   händer där. *Visat:* sidan fick nyhet 1 igen, och nästa order gjordes aldrig fast sidan slutade vänta på den. 300 slumpade
   spel tappade 5 order. *Rättning:* ett nummer på varje svar. Prövat: 0 tappade, och crate-testerna är gröna.
3. **En spelare kan slå ut rummet för alla, för gott.** Ett stort men giltigt tal som fart (`3e38`) gör platsen oändlig på
   68 steg (`walk.rs:286`). Tråden skriver talet men vägrar läsa det, så ingen sida kan läsa världen mer, inte ens
   när spelaren har gått. *Visat:* också i `vy-room` med en byggd regelmodul. *Rättning:* en högsta fart i `Gait`, och ett
   steg som inte ger ett ändligt tal görs inte.
4. **Den som kommer tillbaka medan den gamla platsen finns kvar får börja om.** `Room::joins` ser bara dem som har
   gått ut (`room.rs:177`). Det händer när frågorna når servern men svaren uteblir, vid två tryck på "gå med"
   (det första svaret kastas, `table.rs:420`), och när `join` hinner före `leave`. *Visat i `vy-room`:* gick med 40 i liv,
   kom tillbaka med 100. Den gamla platsen är upptagen i tio sekunder, så ett rum för två säger "fullt". Nästa gång kan
   man få det äldsta sparade i stället för det senaste. *Rättning:* låt numret ta över det den gamla platsen har, spara ett
   per nummer, och lämna en plats vars `join` ingen längre väntar på.
5. **Laddningen kan stå still för alltid, med modulens eget exempel.** Bara en frame som börjar på 0 får ta något tungt
   (`load.rs:326`, `store.rs:316`), men exemplet börjar på det som redan är ritat (`load.rs:25`). *Visat:* med 0,1 miljoner
   ritat blev ett ovägt arbete aldrig gjort på 10 000 frames. Samma sak efter `too_much()`, och i `Store::frame(3 500 000)` med
   en figur på 0,9 MB. `docs/SDK.md` lovar att en gammal tabell aldrig stoppar sidan.

**Bör rättas**

6. **En order som inte går att läsa låser spelaren.** `Mirror::order` (`room.rs:446`) tar emot en order med ett tal som inte
   är ändligt, eller en text på 600 tecken. Den ligger först i varje fråga, och inget efter den når fram. *Visat:* efter
   tio sekunder har rummet inte tagit ett enda steg från spelaren.
7. **Den som laddar en plats springer vidare i rummet.** När inga steg kommer gäller det senast hållna utan slut
   (`room.rs:256`). *Visat:* 120 meter på 20 sekunders laddning. *Rättning:* släpp allt efter en kort stund.
8. **Laddaren kan gå över 64 MiB.** `Loader::ahead` (`load.rs:332`) räknar inte med det platsen man är på väntar på.
   *Visat:* 84 av 64 MiB, när en fil kom sent.
9. **Man kan gå genom tunna murar som är höjder.** Testet `a_dash_goes_through_nothing` går igenom på sin startpunkt.
   *Visat:* från 100 startpunkter gick 20 rusningar genom samma mur på 0,3 meter, och med 7 m/s gick 30 av 200 genom
   en på 0,1. Över 22,4 meter i ett steg passeras också hus (`walk.rs:306`).

**Mindre**

10. En order som `order()` tagit emot försvinner tyst när platsen går förlorad och sidan går in igen. *Visat.*
11. Ett enda nätfel, eller att trycket hann bli för gammalt, gör att `says_who` ger upp utan att säga det
    (`table.rs:502`). Svaret på en äldre fråga om underskrift lämnas till sidan som om det inte vore bordets. *Visat.*
12. Ett spel som inte skriver `Rules::knows` förlorar det sparade för den som har sagt vem den är (`room.rs:79`). *Visat.*
13. Åtta som går in och ut raderar det som sparats för andra, också för konton (`room.rs:45`). *Visat.*
14. `skin_bytes` är en säker funktion som i wasm kan skriva utanför sin lista: längdprovet slår runt i 32 bitar för 2^30
    hörn (`m3.rs:350`). `Asset` stoppar sådana filer, så bara ett direkt anrop når dit. *Räknat, inte kört.*
15. `ahead` avslutar inte sin sista markering (`load.rs:333`), så `vy-cli weigh` lägger resten av framen på det arbetet. *Visat.*
16. En värld som inte går att läsa ger `Joins` för alltid i stället för ett skäl (`table.rs:477`). *Visat.*
17. En värld över 64 KiB stänger rummet för alla, och inget i `vy-rules` varnar. *Visat i `vy-room`.*
18. En kropp på 3 MB med klipp, eller en mycket stor del, ryms inte i någon frame (12 miljoner), och `Store` kan inte säga
    vilka det gäller, som `Loader::too_heavy` gör. *Räknat.*
19. Vad alla trycker på skickas till alla, också när `put_world` döljer något (`room.rs:292`). *Läst.*
20. `docs/bygg/README.md:368` och `:417`, `hotanalys-byggserver.md:67` och listan i `CLAUDE.md` nämner inte `vy-rules`.

## Prövat utan fynd

- 200 000 slumpade anrop till rummets funktioner: ingen panik och ingen läsning utanför. En lista tar aldrig mer plats än
  frågan har byte. En biljett når bara sin egen plats, och ett konto går inte att ta med ett påhittat nummer.
- Över en tråd som tappar och kastar om görs ingen order två gånger, och inget tryck tappas eller görs om.
- 8 000 lägen i slumpade gårdar: ingen fastnar, och ingen hamnar i något som är ett `Solid`.
- Byggtjänsten: filreglerna är orörda, sidan får bara `vy-sdk`, och låsfilen är den cargo själv skriver. `vy-rules` har
  varken byggskript, makron som körs eller beroenden. En sida med ett bord får adressblocket exakt en gång.

**Bevis.** Gröna: `vy-rules` (37 och 4 dokumentprov), `vy-sdk --lib` (156), `vy-room --lib` (25), `vy-bygg --lib` (12),
`cargo fmt --check`, `spec_trace.py` (469 av 469). `vy-room --test arena` faller här för att `arena.wasm` inte är byggd.
Inga guldbilder är ändrade.

**Inte prövat.** Konformanssviten, clippy, `vy-cli`, `vy-shell`, `vy-dev`, byggtjänstens bild, en riktig webbläsare med två
spelare, och vad laddningen kostar i klienten (talen i `docs/notes/laddaren.md` är byggarens).

**Nya beroenden.** Inga utifrån. `vy-rules` är ny i repot och har själv inga.

**Hotbild.** Ingen ny import. Regelmodulen är instängd som förut. Fynd 3, 4 och 13 är vad en ändrad sida kan göra mot andra i
samma rum.

## Rättat i adcc0f12

1. Rättat: testet kräver nu `vy-abi` och `vy-rules`, och att `vy-rules` är utan beroenden (läst, inte kört).
2. Rättat: varje svar har ett nummer. Dubbla och omkastade svar från samma steg förbigås.
3. Rättat för `Walker`: högsta fart i `Gait`. Egna regler får själva se till det, och `fits` prövar. 200 000 påhittade frågor
   gick att läsa hela vägen.
4. **Delvis**: i ett rum med lediga platser får man tillbaka sitt. I ett fullt rum säger `join` fortfarande "fullt"
   (`room.rs:202` söker en ledig plats före den gamla), och bordet ger upp. *Visat* med två av två platser. *Rättning:*
   `comes_back` (`table.rs:444`) lämnar först den gamla biljetten, och försöker igen en stund vid 503.
5. Rättat: med 0 till 7,9 miljoner ritat kom laddningen alltid fram, aldrig två frames i rad över budgeten.
6. Rättat.
7. Rättat: efter en kvarts sekund hålls inget.
8. Rättat: platsen man är på har sitt utrymme kvar.
9. Rättat: 20 000 rusningar mot en mur på 0,1 meter, ingen kom igenom.
10. Rättat (`undone`). 11. Rättat. 12. Rättat: `knows` måste skrivas.
13. Rättat. Kvar i kanten: med 16 konton sparade knuffar en gäst ut det äldsta.
14–20. Rättat (`CLAUDE.md` är ägarens).

**Nya fynd**

21. **Bör rättas. En plats som tagits över får aldrig veta det** (`room.rs:240`, `:387`). Sidan får vanliga svar, inget den
    gör händer, och platsen hålls upptagen så länge den frågar. Det händer den som varit tyst i 1,5 sekunder när samma konto
    säger vem det är på en annan enhet, och kan hända när två `join` kommer fram i omvänd ordning (då töms den nya). *Visat*
    för kontot: efter 19 sekunder 60 obesvarade steg och ingen kropp. *Rättning:* svaret för en tömd plats säger det, och
    bordet lämnar den.
22. **Bör rättas. Kontots sparade går förlorat när sidan läses om snabbt** (`room.rs:284`). Säger den nya sidan vem den är
    inom 1,5 sekunder efter den gamlas sista fråga får den inget, och frågar inte igen. *Visat:* 40 i liv blev 100, också
    sedan alla gått. *Rättning:* när den gamla platsen släpps ges det sparade till den plats som har samma konto.
23. **Mindre.** Efter en kvarts sekund blir frågan `Ask::default()` (`room.rs:330`). Har `Ask` en riktning att titta åt
    vrids figuren till noll vid hack. *Läst.* *Rättning:* låt spelet säga vad "släppt" är.
24. **Mindre.** Glömmer sidan `loader.begins` står laddningen still efter första framen, utan att något säger till
    (`load.rs:338`). *Läst.*

**Bevis för adcc0f12.** Gröna: `vy-rules` (45 och 4 dokumentprov), `vy-sdk --lib` (162), egna försök (borttagna efteråt).
**Inte prövat:** övrigt som ovan, också `vy-shell`.

**Rekommendation.** Merge efter resten av 4. 21 och 22 bör rättas innan ett spel byggs på biblioteket.

## Efter granskningen

Skrivet av den som byggde. Resten av 4 och fynden 21–24 är rättade i commiten efter adcc0f12, var och en med ett prov:

- 4: den som kommer tillbaka lämnar först den gamla biljetten och väntar upp till tolv sekunder på att rummet släpper den.
- 21: svaret för en övertagen plats säger att den är det, och bordet lämnar den (`Why::Elsewhere`). En sida som frågar om
  plats två gånger väntar på det första svaret innan den ställer den andra frågan.
- 22: när den gamla platsen släpps får den nya det som låg i den, om den gamla inte frågade något efter att den nya kom.
- 23: spelet säger vad "släppt" är (`Rules::released`), och allt är släppt om det inte säger något.
- 24: en laddare som ingen säger `begins` till tar tredje frågan efter en full frame för en ny frame.
