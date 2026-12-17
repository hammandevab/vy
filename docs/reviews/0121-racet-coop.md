# 75a5ad9 – Racet som coop: två människor fyller samma cykel först

Granskad: commit `75a5ad9` ovanpå `0390edf` (origin/main). Jag skrev inte koden och har inte ändrat
i den. Mina tester ligger i `modules/arena/rules/src/review_0121.rs` (åtta), och en rad i `lib.rs`
tar in dem. Sex är gröna. Två är ignorerade och visar fynd 1 och 2.

**Dom.** Slå ihop. När någon kommer in gör ändringen det du bad om: den som kommer åker med den
som är ensam med en bott, vilken plats någon av dem än bad om. Men regeln gäller bara i det
ögonblicket:

- **Ditt beslut:** två som blir kvar på var sin cykel förblir isär, i loppet och i alla lopp
  efter det (fynd 1). Ett rum som byter till Racet från ett annat spel delar ofta på två (fynd 2).
- **Liten:** två texter beskriver fortfarande regeln som den var före ändringen (fynd 3).

**Vad ändrades.** I `race_place_for` har två villkor bytt plats. Att den andra på cykeln är en
människa väger nu tyngst, och platsen man bad om kommer i andra hand. Dessutom finns ett nytt test
i `tests32` och tre rader i anteckningen.

**Spec-id som berörs.** Inga.

**Risk.** Liten. Ändringen gäller bara vilken plats en människa får när den kommer in i ett lopp.
Tråden, regelmodulen och sidan är oförändrade. Den som kommer in ensam, eller när ingen är
ensam, får sin plats som förut.

**Bevis.**

- **Reglerna:** 510 gröna och 8 ignorerade med mina tester (504 och 6 utan). Mina två faller med
  `--ignored`. fmt är rent, och clippy med `--all-targets -D warnings` är rent.
- **Rummet:** `vy-room`s 22 Arena-tester är gröna mot en `target/rooms/arena.wasm` som jag byggde
  om från commiten.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Det ägaren bad om? | Ja. Jag prövade alla nio par av önskemål, i starten och mitt i loppet. Den andra hamnar alltid på den förstes cykel, och den förste får platsen den bad om (grönt). |
| 2. Tre till tolv | Cyklarna fylls två och två. Som mest sitter en människa ensam med en bott, och människorna tar så få cyklar som går. Den trettonde får nej, och servern säger att rummet är fullt (grönt, 20 frön). |
| 3. Lämnar och kommer tillbaka | Den som kommer tillbaka hamnar hos sin kamrat igen, också när de två har bytt plats under tiden (grönt). Men se fynd 1. |
| 4. Kommer in mitt i loppet | Den tar över bottens plats hos den ensamma, och cykelns läge i loppet följer med. Om de två på cykeln har bytt plats får servern den andra platsens nummer, och inmatningen når rätt säte (grönt). I nästa lopp börjar den på platsen servern känner den vid. Så var det också före ändringen. |
| 5. Utan cykel eller två platser? | Nej. Jag körde 12 frön i 700 steg var, genom hela lopp och med platsbyten. Då kom 4 038 människor in, 1 797 av dem på en cykel där de två hade bytt plats, och 408 fick nej när rummet var fullt. Ingen plats gavs ut två gånger, vilket hade fått `vy-room` att stänga rummet. Alla hade ett eget säte. Den som kom in medan någon satt ensam fick åka med den (grönt). |
| 6. Stämmer det med rummet? | Ja. Sidan skickar sin önskan i bit 2–3 i inställningens fjärde byte (`write_join_seat`). Regelmodulen läser den med `wire::join_seat` och anropar `State::join_seat`, och ändringen ligger bakom det anropet. En sida som inte skickar någon inställning ber inte om någon plats, och den åker ändå med den som är ensam (grönt). |

## Fynd

**1 (ditt beslut). Två som blir kvar på var sin cykel kör med var sin bott, också i nästa lopp.**
Ta tre vänner: A och B delar cykel 0 och C kör cykel 1. Om A går sitter B och C med var sin bott,
och så förblir det i alla lopp efter det (`race_start` ställer var och en på platsen den kom in
på). Bara en fjärde som kommer in kan para ihop dem. Att rätta det kräver att en människa kan
flyttas till en annan cykel. Det klarar inte rummets platsnummer i dag: servern känner spelaren
vid platsen den kom in på, och `seat_of` kan bara byta plats inom en cykel. Det behövs alltså en
karta från plats till säte i reglerna och i tråden, med en ny trådversion. Det naturliga
ögonblicket är mellan två lopp, när alla ändå ställs på griden.
Test: `review_0121_two_left_apart_ride_together_by_the_next_race`.

**2 (ditt beslut). Ett rum som byter till Racet delar ofta på två.** Två spelar Utslagning, och
värden byter till Racet. Alla behåller sin plats, och i Racet är en cykel två platser bredvid
varandra. Om den andra kom in medan en runda pågick tog den en botts plats i sitt lag, ofta inte
plats 1. I 124 av 400 rum (frö 0–199, när den andra kom 20 eller 60 s in i rundan) åkte de två
på var sin cykel med var sin bott. Kom den andra före rundan hamnade de alltid ihop (0 av 400).
Det rättas på samma sätt som fynd 1.
Test: `review_0121_a_room_turned_to_the_race_seats_two_together`.

**3 (liten). Två texter beskriver regeln som den var förut.** I `docs/EXEMPEL.md` står "i menyn
väljer man var man börjar". Doc-kommentaren till `State::join_seat` i `lib.rs` säger att man får
den plats man bad om när den är ledig från människor. För den andra av två gäller inget av det
längre. Menyns "Börja som förare" är nu en önskan som gäller först när ingen sitter ensam.
Anteckningen är rättad. Det här går inte att pröva med ett test.

**Rekommendation.** Slå ihop. Fynd 1 och 2 behöver ditt beslut: ska två som sitter på var sin
cykel paras ihop före nästa lopp? Det blir i så fall ett eget arbete med ny trådversion. Fynd 3
är två meningar och kan rättas på samma gren.

## Efter granskningen

Fynd 3 är rättat i commitet efter den här sidan: EXEMPEL och kommentaren till `State::join_seat` beskriver den nya regeln.

Fynd 1 och 2 avgör ägarens ombud så här: de rättas inte nu. Att flytta en människa till en annan cykel kräver att platser kartläggs till säten i reglerna och en ny trådversion. Det blir ett eget arbete om ägaren saknar det när han spelar. Testerna står ignorerade.
