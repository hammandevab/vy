# #183 – Kullen: egna rörelser, glödande kronor och plats för fyra spelare

Granskad gren: **kullen-2** (d7321818), mot `main`. Granskaren slog ihop grenarna men skrev inte världen, figurerna eller bränslevakten. Spelets yta
(`vy_sdk::hud`, `menu.rs`) och webbvisningens klick granskas i 0225, för dem skrev den här granskaren.

**Dom.** Godkänd, när byggservern är grön.

**Vad ändrades.** Hjälten slår, går, rullar och faller med rörelser som projektet gjort självt, och är högerhänt på skärmen. Träden sparas som grenar och kvistar
och växer fram i sidan (filerna för träd gick från 3,4 till 0,4 MB), kronorna släpper igenom ljus, molnen driver och träden byter form utan hopp. SDK:n får
`thrift` och ett läge för klipp i reglernas egen tid. `vy-dev import` ger varje del av en figur bara sina egna leder.

**Spec-id som berörs.** SPEC-5.3.3 (budgeten, läst mot). ABI:t är orört.

**Risk.** Fyra spelare och tre vakter nära i högt gräs stoppade sidan före ändringen (8,06 miljoner). Nu är dyraste bildrutan 7,08.

**Fynd.**

1. *Rättat här:* två figurfiler ändrades i båda grenarna. De senaste är tagna och omgjorda med `leder.py`, så att varje del skickar 13 till 67 leder i stället för 90.
2. *Rättat här:* provfallet tryckte på Spela innan titeln fanns. Det trycker vid bildruta 240 nu, och `tools/crowd_fuel.sh` mäter därför åter spelet och inte titeln.
3. *Litet:* bränslevakten räknar med uppmätta kostnader (`TRIANGLE`, `JOINT`, `POSE` i `thrift.rs`). Ändras klientens priser måste de mätas om. `crowd_fuel.sh` säger
   till, men körs för hand. *Lägg den i byggserverns prov när den är snabb nog.*
4. *Litet:* sidans filer är 14,8 MB. Första besöket hämtar 12 MB packat.
5. *Rättat här:* SDK:n gick över SPEC-12.3.1 (404 800 tokens av 400 000). Platserna är nu en egen crate, `vy-place`, som bara använder det SDK:n visar utåt; priserna
   för en bildruta (`thrift`) är kvar i SDK:n. Kvar till taket: omkring 12 000.
6. *Litet:* titeln kommer vid bildruta 215 i stället för 190, för träden byggs i sidan. Omkring en halv sekund på en vanlig dator.

**Bevis.** SDK:ns prov (246), Kullens regler (11), clippy och 469 av 469 spec-id är gröna. `crowd_fuel.sh`: 7,08 av 7,30, hälften under 6,42. Provfallen: högst 5,59.
Ensam i nya motorn är striden och titeln sedda, och båda guldbilderna innan de byttes.
**Inte prövat:** ett riktigt rum med fyra spelare, telefon, grafikkort.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. **Rekommendation.** Merge.
