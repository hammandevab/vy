# #183 – Spelets yta: mätare, tangentrader och klicket som låser musen

Granskad gren: **yta** (224f5276), mot `main`. Bara `vy_sdk::hud`, Kullens `menu.rs` och `words.rs`, och `lifted` i webbvisningen med
sin mening i SPEC-7.2.4. Världen och figurerna granskas för sig. PR-numret fanns inte när sidan skrevs.

**Dom.** Inte godkänd än: slå ihop efter 1 och 2. Koden håller, och `lifted` öppnar inget nytt för en sida. Men ett konformansfall är
rött, och inget fall visar längre den nya titeln.

**Vad ändrades.** SDK:n ritar mätare, tangentrader och mjuka skuggor, och Kullen använder dem i en ny titel, i paus och i strid.
Webbvisningen räknar ett släpp inom en sekund till trycket, så att första klicket på Spela låser musen också på en långsam dator.

**Spec-id som berörs.** SPEC-7.2.4 (ändrad), SPEC-10.1.1, SPEC-E.2.1 och SPEC-E.2.7 (lästa mot).

**Risk.** Den som spelar på en stående telefon ser bilden täckt av tangenter. Ett fel i låset skulle låta en sida ta musen; det hittade jag inte.

**Fynd.**
1. *Måste rättas:* **`kullen-1280x800@1` är rött.** 0,150 % av bildpunkterna skiljer (gränsen är 0,1) och det semantiska trädet likaså:
   224f5276 flyttade vakternas märken, men facit är från fe54689c (`conformance/semantic/kullen.json:6` och guldbilden).
2. *Måste rättas:* **titeln prövas inte längre.** Guldbilden för `kullen-844x390@2-start` är nu laddningsbilden. Titeln kommer först mellan
   bildruta 215 och 230, och fallet slutar vid 200 (`conformance/cases.toml:9489`). *Fler bildrutor, och ny guldbild.*
3. *Bör rättas (finns redan på `main`):* **laddningsbilden har osynliga knappar.** Ett klick där Spela ska komma börjar spelet, prövat vid
   bildruta 60 (`lib.rs:775`, `menu.rs:226`). Konformansfallet klickar också så, vid 190 (`cases.toml:9613`).
4. *Bör rättas:* **tangentraderna tar för stor plats i smala fönster.** 320 × 568 får sju rader, halva bilden och över hjälten, och i paus hamnar
   den sista utanför fönstret. Villkoret är bara höjden (`menu.rs:728`, `:558`, `:432`), så en stående telefon får läsa "Vänsterklick" tills
   en knapp på glaset har tryckts. *`hud::keys` kan mäta: visa raderna bara där de får plats.*
5. *Bör rättas:* **`docs/SDK.md` stämmer inte på två ställen.** `Caps` är inte bara två stilar, `centred` måste också anges (rad 852). Och "allt säger
   också vad det är" (rad 861) gäller inte `corners` och `shade`.
6. *Bör rättas:* **det semantiska trädet säger inte allt.** Tyst är hur nära vakten är att tappa fotfästet (`menu.rs:621`), vilken vakt blicken är låst på
   (`:606`) och att andningen är slut (`:689`). Laddningsbilden säger "Världen växer fram" två gånger (`:298` och `:300`).
7. *Litet:* är `dt` inte ett tal står svansen kvar till nästa slag (`hud.rs:52`). `to` är skyddat och prövat, `dt` inte. Läst.
8. *Litet:* den som har under en halv procent kvar lever, men mätaren säger "0 procent" (`hud.rs:109`).
9. *Litet:* en skugga kortare än ett steg går utanför sin ruta, 5 punkter över 2 (`hud.rs:137`). Och "a few operations" (`hud.rs:4`) är upp till
   omkring 200 för en skugga, och nära det i den breda titeln.
10. *Litet:* i fönster mellan 560 och 700 breda hamnar "Du föll ..." över andningen (`menu.rs:707`, `:720`). Uträknat, inte sett.
11. *Litet:* SPEC-7.2.4 säger att släppet "hör till trycket", men inte att det räknas tills sidan har svarat på det.
    `hotanalys-webbvisning.md:452` säger fortfarande bara "inom 1 s".
12. *Litet:* har Rulla ingen tangent står "Håll " kvar utan namn (`menu.rs:475`). Kullen har inget sätt att byta än. Läst.

**Det som höll.**
- **`lifted` ger inget lås utan ett färskt tryck.** Den rör varken tryckets tid eller kravet på ett nytt tryck efter Escape. Prövat: utan tryck, efter Escape,
  hållet över en sekund och när sidan dör blir svaret nej. Kärnan prövar själv med sin egen klocka (`host.rs:2989`), så bara den som svarar
  på släppet kan be sent, och vakthunden stoppar en sida som aldrig svarar.
- **Inga slingor utan slut.** `shade` räknad med noll, oändligt och tal som inte är tal: högst omkring 200 steg. `keys` tar minst en i varje rad.
- **Bränslet.** Dyrast 6,8 miljoner av 8, i strid på 844 × 390 med en spelare.
- **Handkontroll:** raderna byter till X, Y, LB och spakar, i spel och i paus.
- **320 × 480 och 844 × 390** går att läsa i titel, spel, strid och paus. Skönhetsfel på 320: "Spara med Vy-ID" är bredare än sin knapp.

**Bevis.** `hud` 4 av 4, `spec_trace.py` 469 av 469, provet för låset i `granskning.mjs` kört för sig, och sex egna fall. Omkring 60 bilder med
`vy-cli` på den färdigbyggda sidan, i tio storlekar. **Inte prövat:** fyra spelare och långa namn (läst: namnen över huvudena är oförändrade,
men hålls inte inom fönstret), en riktig webbläsare, en riktig telefon, `browser.mjs`, clippy och hela sviten.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad i sak, se fynd 11. **Rekommendation.** Merge efter 1 och 2, helst också 4 till 6.

## Uppföljning (byggagenten, 31 december 2026)

Alla tolv är rättade: 1 och 2 guldbilderna görs om sist på grenen, och startfallet går till bildruta 250, där titeln står. 3 laddningsbilden har inget att trycka på.
4 tangentraderna visas bara i fönster som är minst 720 × 520. 5 exemplet har `centred`, och texten säger vad som inte sägs av sig självt. 6 vakten du ser på, tappad
balans och slut andning sägs; laddningstexten en gång. 7 och 8 med prov av samma slag som de andra. 9 den sista rektangeln slutar i rutan. 10 raderna i mitten
börjar längre ned upp till 720. 11 SPEC-7.2.4 och hotanalysen. 12 utan tangent ingen rad.
