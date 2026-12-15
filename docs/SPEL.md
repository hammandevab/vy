# Ett spel från grunden

Hur ett spel på Vy byggs, efter de två spel som finns i repot: **Hopp 3D** (`modules/hopp3d`, en
spelare, plattformar i 3D) och **Arena** (`modules/arena`, förstaperson för upp till tio i ett
rum på servern, med bottar). Läs del 2 (SDK:t) och del 4 (3D-lagret) först. Här står hur
delarna sätts ihop till ett spel, vad som är svårt och hur det hålls rätt med tester.

## 1. Delarna i ett spel

Ett spel på Vy har fem delar. Håll dem isär, så går var och en att pröva för sig.

| Del | Vad den gör | Hopp 3D | Arena |
| --- | --- | --- | --- |
| **Världen** | Reglerna: vad som händer när tiden går och spelaren gör något. Ren Rust, utan `vy-sdk`. | `world.rs`, `course.rs` | crate:n `modules/arena/rules` |
| **Sidan** | Tar emot tangenter och mus, låter världen gå och bestämmer vad som ritas och hörs. | `lib.rs` | `lib.rs`, `client.rs` |
| **Ritningen** | Modeller, scen och ljus i 3D-lagret, och HUD i 2D ovanpå. | `three.rs`, `models.rs`, `foes.rs` | `three.rs`, `models.rs`, `rig.rs`, `arms.rs` |
| **Ljudet** | Korta ljud vid händelser och musik i delar. | – | `sound.rs`, `music.rs` |
| **Nätet** | Rummet på servern: samma regler, körda där, och tråden mellan sida och rum. | – | `rules/src/wire.rs`, `modules/arena/room` |

Världen ska kunna köras utan sidan, i ett vanligt test, och utan klocka eller slump utifrån.
Allt annat bygger på det.

## 2. Tiden

Sidan får tiden som `dt_ms` i `frame`. Läs aldrig en klocka. Sidan ska rita samma sak varje gång
med samma inmatning (determinism, del 2).

- **Fasta steg.** Samla `dt_ms` och låt världen ta steg av fast längd, hur bilderna än kommer.
  Hopp tar steg om 4 ms (`world::STEP_MS`), så ett spel går lika fort i 30 och 144 bilder i
  sekunden. Rita det senaste steget, eller mellan de två senaste om rörelsen ska vara mjuk.
- **En motor utan tick.** Arenas regler går en millisekund i taget (`State::tick`), men de körs
  bara vid de millisekunder då något händer: `State::next_event` säger när nästa är, och
  `State::advance(now)` hoppar dit. Det måste ge exakt samma värld som att ta varje millisekund
  (`State::advance_by_ticks`). Varje ny regel prövas mot det, med slumpade inmatningar, och testet
  jämför hela världen byte för byte. En ny sak som tar tid, som en granat eller en flagga som
  ligger, behöver ett "nästa gång" i `next_event`. Annars hoppar motorn förbi den.
- **Heltal.** Arena räknar i heltal, 64 000 enheter på metern (`geo::M`). Sidan och rummet ska
  räkna lika, och flyttal kan skilja mellan maskiner. Sinus, kvadratrot och vinklar finns som
  heltal i `rules/src/trig.rs` och `geo::isqrt`.

## 3. Världen: kroppar, banor och kollision

- **Banan är lådor.** En bana i Arena är en lista av lådor (`geo::Solid`: från och till i x, y
  och höjd, och ett utseende). Den skrivs med konstanta funktioner i `maps.rs`:
  - `Side::new().b(...)` ställer en låda på golvet, och `.o(...)` lägger en låda mellan två höjder.
  - `.stair(...)` och `.ramp(...)` ger trappor och ramper.
  - `.both()` speglar ena halvan till den andra, så att lagen får samma bana.

  Ett rutnät över banan (`index_of!`) gör att kollisionen bara ser de lådor som är nära.
- **Figuren är en kropp.** Den har fötter, höjd och ducka (`geo::Body`). `Ground::step` är
  definitionen av hur en figur rör sig: ett steg längs golvet, upp på det som är lägre än ett steg
  och ner annars. Ett hopp har en hastighet uppåt som ändras med jämna slag. Allt är heltal, och
  samma funktion körs i sidan (för spelarens egen figur) och i rummet.
- **Skott och syn.** En stråle mot lådorna och mot figurernas former (`rules/src/shot.rs`). Ett
  skott som går genom något tunt tappar kraft efter vad det går igenom.
- **Det som går sönder.** Lådor med vissa utseenden har en nummerbit, och världen håller vad som
  är borta som en bitmask. Marken utan dem räknas fram vid behov.
- **Bottarnas vägar.** Ett nät av rutor om en meter över golvet, och avstånden till ett antal
  platser värda att gå till räknas fram första gången de behövs (`nav.rs`). En bot går mot den
  närmaste rutan på vägen och tänker om några gånger i sekunden. På stora banor används en lista
  av vägar i stället (`ways.rs`).

## 4. Ritningen

- **Modeller en gång, poser varje bild.** En modell (hörn och trianglar) skickas till klienten en
  gång med `m3_model`. Varje bild är sedan en `SCENE` med kamera, sol och dimma och en `MESH` per
  synlig del, med en matris. Det som rör sig ritas om med en ny matris, inte med en ny modell.
- **Bygg lite i taget.** En bild får kosta ungefär 8 ms. Att räkna fram modeller tar tid, så både
  Hopp 3D och Arena har en kö av jobb och tar några per bild: det närmaste och det som behövs för
  att spela först, resten efter. Ritningen ritar det som är klart. En sida som bygger allt i
  första bilden stängs av för att den tar för lång tid.
- **Rita bara det som syns.** Varje ritad triangel kostar bränsle (del 4). Hoppa över det som är
  bakom kameran eller för långt bort, och ta bort det minst viktiga först när bilden blir dyr.
  Hopp 3D tar det bortersta gräset först, sedan molnen.
- **Ljus och glas** (del 8): solen och dimman i scenen, punktljus för mynningsflammor och eld,
  och glas för det som är genomskinligt eller lyser. Arena har ett ljus per miljö
  (`three::weather`), och varje bana väljer en miljö.
- **Förstaperson.** Armarna och vapnet ritas sist, nära ögat. Figurerna är delar (huvud, bål,
  armar, ben), var och en en modell, och ställs i pose av ett skelett i sidan (`rig.rs`).
- **Bilder.** Texturer och ljud är resurser i manifestet (PNG och QOA) och hämtas med sidan.
- **HUD.** Tvådimensionellt ovanpå 3D-lagret med de vanliga ritanropen: hälsa, ammunition, karta
  och meddelanden.

## 5. Styrning och menyer

- **Muslåsning** (del 5). Sidan ber om låset efter ett klick och får sedan musens rörelse som
  skillnader. Escape är klientens och släpper låset. Sidan ska fungera utan lås också, för den
  som inte vill ge det.
- **Tangenter som går att ändra.** Arena har en lista med vad varje tangent gör (`keys.rs`), sparar
  den i sidans lagring och visar den i en flik i menyn. Lägg en ny sak sist i listan, så att en
  sparad lista från förut fortfarande går att läsa.
- **Menyer** byggs med `vy_sdk::ui` och har ett semantiskt träd, så att de går att använda med
  tangentbordet och en skärmläsare (del 2, avsnitt 7).

## 6. Ljud

Ljud är resurser som laddas upp till klienten en gång (del 6). Spelet säger *vad* som hörs och
var. Sidan räknar fram styrkan och vänster–höger efter avståndet och riktningen till lyssnaren.
Händelser i världen, som ett skott eller ett steg, blir korta ljud med en plats. Musik spelas i
delar som följer varandra. Arena gör sina ljud med ett skript (`modules/arena/res/make_sounds.py`)
och packar dem till en resurs.

## 7. Flera spelare: rum

Ett rum är världen körd på servern. Sidorna skickar vad spelarna gör och får tillbaka hur det
står till (del 9).

- **En regelcrate, två mål.** Arenas regler kompileras både in i sidan och till en egen
  regelmodul: wasm utan importer, `no_std`, som servern kör med bränsle och ett minnestak
  (`modules/arena/room`, exporterna `room_open`, `room_join`, `room_sync`, `room_leave`,
  `room_info`). Håll tillståndet i fasta fält, utan att allokera i varje steg, så hålls rummets
  kostnad nere.
- **Inmatning med nummer och tid.** Sidan skickar varje sak spelaren gör med ett löpnummer och
  sidans tid. Rummet tar det som är nytt och låter ett drag gälla från när det gjordes, högst
  `LAG` (400 ms) bakåt, så att den med långsamt nät inte förlorar på det.
- **Förutsägelse.** Sidan låter spelarens egen figur gå direkt med samma `Ground::step` som
  rummet. När svaret kommer rättar den sig mjukt mot rummet. De andra figurerna ritas efter
  den väg rummet senast sa att de tar.
- **Tråden har en version.** Svaret är bytes i en fast ordning, med en version först
  (`wire::VERSION`). Ändras något i ordningen höjs versionen, och en sida med en annan version
  vägras. Pröva att allt som skrivs läses tillbaka lika (`write_view` och `read_view`).
- **Bottar i reglerna.** Bottarna tänker i rummet, deterministiskt ur rummets frö, och kostar
  bränsle som allt annat. En bot som tänker för ofta gör rummet dyrt.
- **Fusk.** Sidan bestämmer inget som räknas: rummet prövar varje skott, köp och steg. Sidan får
  bara veta det spelaren får veta. Arena skickar till exempel inte var det andra lagets minor
  ligger förrän man är nära.

## 8. Tester som håller ett spel

- **Reglerna nativt.** `cargo test` i regelcrate:n. Varje regel har ett test som visar att den gör
  det den ska, och ett som slumpar inmatningar och jämför `advance` med `advance_by_ticks`.
- **Banorna.** Arena prövar varje bana i tester:
  - Inga springor mellan 5 cm och 1,5 m, där man fastnar.
  - Ingen start ser in i den andra.
  - Varje plats bottarna går till går att nå från varje start.
  - Inget i luften står utan något under sig.
- **Bottarna.** Rundor med bara bottar ska ta slut, och båda sidor ska kunna vinna.
- **Sidan mot SDK:ts mock.** Sidans tester kör bilder och händelser utan klient och läser vad den
  ritade och vilka ljud den bad om (del 2, avsnitt 10).
- **Bilder.** Ett exempel i regelcrate:n skriver ut ett ögonblick ur ett rum som de bytes rummet
  svarar med (`rules/examples/moment.rs`). Konformansfallen ger sidan de svaren i stället för en
  server, och klienten jämför bilden med en guldbild.

## 9. En karta över Arena

| Fil | Vad den har |
| --- | --- |
| `rules/src/lib.rs` | `State`: rummet, `tick`, `next_event`, `advance`, inmatningen, köp och rundor |
| `rules/src/geo.rs` | Kroppar, lådor, marken, steget, hopp |
| `rules/src/maps.rs` | Banorna som konstanta lådor, starter, platser för bottarna, miljö |
| `rules/src/shot.rs`, `weapons.rs` | Skott, strålar, vapnen och deras tal |
| `rules/src/nade.rs` | Granater och det som flyger och ligger |
| `rules/src/bot.rs`, `nav.rs`, `ways.rs` | Bottarna och deras vägar |
| `rules/src/wire.rs` | Tråden mellan sida och rum |
| `room/src/lib.rs` | Regelmodulen som servern kör |
| `src/lib.rs` | Sidan: `App`, HUD och tangenter |
| `src/client.rs` | Länken till rummet, förutsägelsen och händelserna |
| `src/three.rs`, `models.rs`, `rig.rs` | 3D: banan, figurerna, vapnen, ljuset |
| `src/sound.rs`, `music.rs` | Ljuden och musiken |
| `src/menu.rs`, `keys.rs`, `shop.rs` | Menyn, tangenterna och butiken |

## 10. Ett nytt spel, steg för steg

1. **En värld utan sida.** En crate med världen och ett test som låter den gå. Bestäm enheten
   (heltal) och steget.
2. **Sidan ritar världen enkelt.** Lådor i 2D eller några få modeller i 3D-lagret. Pröva med
   `vy-cli render`.
3. **Styrningen.** Tangenter och mus, och muslåsning om det är förstaperson.
4. **Modeller som byggs lite i taget,** med en kö. Mät bildens kostnad med konformansens
   `--stats`.
5. **Ljud** vid händelserna.
6. **Rum,** om flera ska spela. Gör regelcrate:n till en regelmodul, skriv tråden med en version,
   låt sidan förutsäga och rätta. Pröva `advance` mot `advance_by_ticks` från början.
7. **Bottar** om rummet ska gå att spela ensam.
8. **Konformansfall** för det som ska se ut på ett visst sätt, och tester för det som ska hålla.
