# PR #169 - Ett helt litet spel att börja från

Granskad commit: **044ba710**, mot grenen under (bacc8e63).

**Vad ändrades.** SDK:t får det ett spel behöver (handlingar, kamera, sikte, fötter, repliker, gnistor, sparning
med Vy-ID), `modules/kulle` är ett helt litet spel, och `vy-dev new --game`, `vy-dev serve` med rum och
`vy-cli shots` gör det till något att börja sitt eget från.

**Spec-id som berörs.** Inga meningar ändras.

**Risk.** Den som kopierar Kullen får dess fel med sig. Ett fel i `keep` kostar en spelare det sparade.

## Fynd

**Allvarligt**

**Fynd 1. Tryck försvinner när bildrutan är kortare än ett steg** (`modules/kulle/src/lib.rs:195` och `:239`).
`ask()` tar trycket ur `acts.takes` i varje bildruta, men `Table::frame` frågar bara efter det när ett steg
görs. På en skärm med 120 eller 144 Hz försvinner över hälften av alla slag, rullningar och hopp, också i det
spel `new --game` ger. *Visat* med ett tillfälligt prov i sidan, 100 tryck på E: 40 slag vid 7 ms per
bildruta, 46 vid 8 ms, 96 vid 16 ms. *Rättning:* spara bitarna i `Page` och töm dem först i det
anrop `frame` gör. Säg det också vid `Table::frame`, och pröva med 7 ms.

**Fynd 2. Fullt lager kan skriva gammalt över det nyare hos kontot** (`crates/vy-sdk/src/keep.rs:445`).
`takes` struntar i om `saves.save` gick, men minns ändå att båda är lika. Nästa gång ser det ut som att bara
den här datorn har gått vidare, och det gamla skickas över det nya utan en fråga. *Visat:* med en tillfällig kvot
i låtsasvärden (som inte har någon, fast klienten har det): sparat på kontot 900, lokalt 5; efter en
omstart står det 5 på kontot och sidan fick inget besked. *Rättning:* minns bara när `save` gick, annars säg
`Tells::Not` och skriv inget till kontot.

**Bör rättas**

**Fynd 3. Det oläsbara skrivs över när det inte går att lägga undan** (`keep.rs:164-178`). Är lagret fullt
eller alla fyra platser tagna svarar `load` `New`, samma svar som första gången, och sidans nästa `save` går
över det. Kommentaren "and says so" stämmer inte. *Visat:* femte oläsbara gav `New`; med full kvot lades inget
undan och den mindre nya sparningen gick igenom. *Rättning:* ett eget svar (`Stays`), och `save` vägrar då.

**Fynd 4. Några versionsbyten gömmer det sparade för gott** (`keep.rs:146`). `takes_up` lägger undan `now` även
när inget är gjort i det, och tomma spel fyller platserna. Växlar en spelare mellan en nyare och en äldre sida
(återställd utgivning, gammal cache) finns ingen ledig plats tredje gången, och `takes_up` svarar `None` för
alltid. *Visat:* sparning med 900 guld; från tredje varvet spelar den nyare sidan med 0 medan 900 ligger kvar
undanlagt. *Rättning:* lägg inte undan ett tomt `now`, och byt plats på de två i stället för att kräva en ledig.

**Fynd 5. Kullens sparning med Vy-ID går aldrig i gång** (`modules/kulle/src/lib.rs:548` och `:577`). Enda
anropet av `shelf.begins` står bakom `has_been`, som bara blir sant efter att hyllan har varit öppen. Ingen
knapp finns. Svaret från `shelf.frame` kastas med `.is_some()`, så den som lägger till knappen får `Two` som
aldrig besvaras, och sedan sparas inget. `load` anropar inte heller `takes_up`. *Visat:* sökning i modulen.
`docs/EXEMPEL.md` säger att Kullen har sparning med Vy-ID. *Rättning:* knapp, besked för `Why`, ett val för
`Two` och `takes_up` - eller ta bort hyllan och `identity` ur det som bara rör den.

**Fynd 6. Ny form ger en fråga i onödan** (`keep.rs:332`). `last` sparas som märket av den gamla formens
byte och läses så efter att sidan bytt form. Har bara den andra datorn gått vidare får spelaren ändå välja,
tvärt emot kommentaren i `sees`. *Visat:* `Some(Two)` där `Took` väntades. *Rättning:* spara formen med märket
och räkna om det.

**Litet**

**Fynd 7.** "Bästa tid" är världens steg (`kulle/src/lib.rs:259`), och `begins` i reglerna nollar dem inte
(`rules/src/lib.rs:215`). Efter "Börja om" räknas alla tidigare varv med, och i ett rum rummets ålder.
*Läst.* *Rättning:* en `began` i `World`.

**Fynd 8.** `Voice::part` utanför filen tystar allt (`crates/vy-sdk/src/sound.rs:142`): värden vägrar hela
listan (`host.rs:3251`). `part(0, 0)` spelar hela filen. *Visat:* `part(30000, 100)` av 24 000 prover ger en
röst som inte `fits`; vägran är läst. *Rättning:* utelämna en tom bit.

**Fynd 9.** `Aim::turns` får panik för `dt` under 0 eller NaN (`aim.rs:326`, `clamp`). Resten av SDK:t tål
det. *Visat.* *Rättning:* `dt.max(0.0)`.

**Fynd 10.** Projektet säger fortfarande Kullen (`crates/vy-dev/src/game.rs:130`): ett namn över 16 tecken
behåller titeln, och laddraden "Kullen växer fram" byts aldrig. Med `--sdk` talar `CLAUDE.md` om en
`Dockerfile` som inte skrivs. *Visat:* `new mitt-fantastiska-spel --game --sdk`, och bilden av titeln.

**Fynd 11.** Har rummet en egen `[workspace]` och sidan `[profile.room]` stannar bygget med "profile `room`
is not defined" (`crates/vy-dev/src/build.rs:266`). *Visat.* *Rättning:* räkna sidans profil bara när rummet
är med i dess arbetsyta.

**Fynd 12.** `Acts::event` svarar `true` för `KeyUp` av en tangent som ingen har (`acts.rs:319`), tvärt emot
"One that is nobody's is the page's" för `KeyDown`. *Visat.*

## Prövat utan fynd

- `vy-dev new --game --sdk`, `cargo test --workspace` i projektet, `vy-dev build` (sida och rum, 4,8 miljoner
  dyrast) och alla 11 raderna i `shots.txt`.
- `vy-dev serve --port 9431`: sidan får rätt adress, 5 000 byte till ett rum ger 413, ett trasigt rum lämnar
  förra bygget kvar. Bevakaren går förbi `target`.
- `Lazy` (den enda `unsafe` i `vy-rules`): håller. `beat`, `ways`, `once`, `lines`: läst utan fynd.
- Siffrorna om de fem provspelarna i `docs/EXEMPEL.md`, och springklippet i `SPEL.md`, stämmer.
- Misstänkt, inte prövat: `crowds` tar inte hänsyn till klipp för knappar, så en bortrullad knapp kan anmälas.
  `mall/` låser en commit på grenen; slås PR:en ihop till en enda commit kan den försvinna.

**Bevis.** Gröna: `vy-sdk --lib` (224), `vy-dev --test mall` (3) och `game::` (2), Kullens alla prov (10),
`cargo fmt --check`, `spec_trace.py` (469 av 469). De tillfälliga proven är borttagna. Guldbilder inte körda.

**Inte prövat.** Konformanssviten (också Kullens två fall), clippy, övriga prov i `vy-cli`, `vy-serve` och
`vy-dev`, `Dockerfile`, webbvisningen, två spelare i samma rum i en klient, Windows.

**Nya beroenden.** Inga utifrån.

**Hotbild.** Ingen ny import.

**Rekommendation.** Merge efter 1, 2 och 5. Fynd 3, 4 och 6 bör rättas innan ett spel med riktiga spelare
bygger på `keep`.

## Efter granskningen

Skrivet av den som skrev koden. Alla tolv fynden är rättade, och varje rättning av beteende har ett prov.

- **1:** det tryckta ligger kvar i sidan tills ett steg har frågat efter det. `no_press_is_lost_on_a_fast_screen`
  trycker 20 gånger vid 4, 7, 8, 16 och 33 ms per bildruta och får 20 slag. Det står vid `Table::frame` och i `SPEL.md`.
- **2:** att båda är lika sparas bara när den här datorn verkligen har samma byte, och hyllan sparar här innan den
  skickar dit. Med fullt lager tar nästa besök det nyare från kontot (`a_full_storage_does_not_put_the_old_...`).
  Mocken har fått en kvot (`state_quota`).
- **3:** `Loaded::Stays`, och `save` svarar `Quota` i stället för att skriva över det som inte går att läsa.
- **4:** ett spel där inget är gjort läggs inte undan, och är alla platser tagna byter de två plats
  (`many_changes_of_page_hide_nothing`, tolv byten).
- **5:** Kullen har knappen "Spara med Vy-ID" i pausen, säger varför när det inte går, frågar när båda har gått
  vidare och tar upp det undanlagda. Menyerna är mätta i fyra fönster, och den som saknar Vy-ID får veta det.
  Inte prövat: hela vägen mot en riktig ID-tjänst med Kullen. Hyllan själv är prövad mot tjänstens regler i mocken.
- **6:** märket räknas om när det sparade läses i en ny form, på båda sidor.
- **7:** `World::took`, räknat från det varv som pågår.
- **8:** en bit utanför filen är dess sista prov, och en slinga som är kortare än klienten tar hörs en gång.
- **9, 11, 12:** rättade som föreslaget. Ett rum med egen arbetsyta är byggt för hand.
- **10:** titeln är alltid projektets namn och skrivs mindre när den är lång (prövat med 60 tecken). `CLAUDE.md` säger
  att `Dockerfile` saknas i ett projekt gjort med `--sdk`.
- **Misstanken om `crowds`:** det som är rullat ur fönstret räknas inte längre. Klipp för knappar syns inte i trädet,
  och det står i beskrivningen. PR:er slås ihop med en sammanslagning, så mallarnas commit finns kvar.
