# Ett spel från grunden

Hur ett spel på Vy byggs, efter de två spel som finns i repot: **Hopp 3D** (`modules/hopp3d`, en
spelare, plattformar i 3D) och **Arena** (`modules/arena`, förstaperson för upp till tio i ett
rum på servern, med bottar). Läs del 2 (SDK:t) och del 4 (3D-lagret) först. Här står hur
delarna sätts ihop till ett spel, vad som är svårt och hur det hålls rätt med tester. Avsnitt 10
tar ett litet spel från en tom katalog till en sida som går, med koden i sin helhet.

Arena och Hopp 3D på `main` kan kräva en ABI som ingen släppt klient kör (se förordet). Läs deras
källor på taggen för din version; ramperna, det som går sönder och minorna i Arena kom efter
v0.8.0. Namnen och filerna nedan är Arenas egna och kan ändras.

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
- **Heltal när reglerna hoppar i tid eller körs i ett rum.** Arena räknar i heltal, 64 000
  enheter på metern (`geo::M`). Med heltal är en rörelse `a + k · s` exakt, hur många steg den än
  delas i, så `advance` blir lika med `advance_by_ticks` (del 9 har resten). Sinus, kvadratrot och
  vinklar finns som heltal i `rules/src/trig.rs` och `geo::isqrt`. Ett spel för en spelare som tar
  varje steg kan räkna i `f32`, som Hopp 3D gör (`modules/hopp3d/src/world.rs`).

## 3. Världen: kroppar, banor och kollision

- **Banan är lådor.** En bana i Arena är en lista av lådor (`geo::Solid`: från och till i x, y
  och höjd, och ett utseende). Den skrivs med konstanta funktioner i `maps.rs`:
  - `Side::new().b(...)` ställer en låda på golvet, och `.o(...)` lägger en låda mellan två höjder.
  - `.stair(...)` och `.ramp(...)` ger trappor och ramper.
  - `.both()` vrider ena halvan ett halvt varv runt mitten till den andra, så att lagen får
    samma bana sedd från var sin ände.

  Ett rutnät över banan (`index_of!`) gör att kollisionen bara ser de lådor som är nära.
- **Figuren är en kropp.** Den har fötter, höjd och ducka (`geo::Body`). `Ground::step` är
  definitionen av hur en figur rör sig: ett steg längs golvet, upp eller ner högst ett steg. Är
  det längre ner börjar figuren falla, och det som är högre stoppar den. Ett hopp har en hastighet uppåt som ändras med jämna slag. Allt är heltal, och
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
  att spela först, resten efter. Ritningen ritar det som är klart. En bild som når den hårda
  gränsen ger ingen bild, och två i rad över budgeten ger sidan en tvingad paus (SPEC-5.3.3).
  Klienten stoppar aldrig en sida som har startat (SPEC-11.3.10), men ett konformansfall med en
  sådan bild underkänns (SPEC-12.2.4).
- **Rita bara det som syns.** Varje ritad triangel kostar bränsle (del 2, avsnitt 4). Hoppa över det som är
  bakom kameran eller för långt bort, och ta bort det minst viktiga först när bilden blir dyr.
  Hopp 3D tar det bortersta gräset först, sedan molnen.
- **Ljus och glas** (del 8): solen och dimman i scenen, punktljus för mynningsflammor och eld,
  och glas för det som är genomskinligt eller lyser. Arena har ett ljus per miljö
  (`three::weather`), och varje bana väljer en miljö.
- **Förstaperson.** Armarna och vapnet ritas sist, nära ögat. Figurerna är delar (huvud, bål,
  armar, ben), var och en en modell, och ställs i pose av ett skelett i sidan (`rig.rs`).
- **Bilder.** Texturer är resurser i manifestet (PNG) och hämtas med sidan. Ljud är inga
  resurser: se avsnitt 6.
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

Ljud byggs in i modulen som QOA med `include_bytes!`, avkodas med `vy_sdk::qoa` och lämnas till
klienten en gång med `snd::sample` (del 2, "Ljud", och del 6). Till och med ABI 1.5 läser inget
anrop en resurs som byte, så där kan ett ljud inte ligga i manifestet. Spelet säger *vad* som hörs och var. Sidan räknar fram styrkan och vänster–höger efter avståndet och riktningen till lyssnaren.
Händelser i världen, som ett skott eller ett steg, blir korta ljud med en plats. Musik spelas i
delar som följer varandra. Arena gör sina ljud med ett skript (`modules/arena/res/make_sounds.py`)
och packar dem i en fil som byggs in i sidan (`modules/arena/res/ljud.vyl`).

### Ljud i rymden (ABI 1.10, under arbete)

Med ABI 1.10 ligger ljuden i manifestet som QOA-filer, och `vy_sdk::sound` gör det som annars är
varje spels eget arbete: platser runt huvudet, musik i lager som byter på takten, väggar, rum och
musik som sjunker undan när någon talar (del 2, "Ljud i rymden och musik"). Låt simuleringen säga
*vad* som hände och *var*, och låt ett enda ställe i sidan göra röster av det. Den kollisionsfråga
spelet redan har räcker som `free` åt `behind` och `Room`. Dela upp bussarna från början: världen,
musiken, talet och menyerna, var och en med ett reglage i inställningarna. Exemplet är `modules/ljud`.

## 7. Flera spelare: rum

Ett rum är världen körd på servern. Sidorna skickar vad spelarna gör och får tillbaka hur det
står till (del 9).

**Börja med biblioteket.** `vy_rules` är gjort för att byggas in i både sidan och rummet, och `vy_sdk::table::Table` gör
allt som går över nätet. Ett spel för en och ett för fyra skrivs likadant (guiden, "Ensam eller flera vid samma bord"):

- `vy_rules::room::Rules` är spelet: hur en värld öppnas, vad ett steg gör, vem som kommer och går, vad en order är. Börja med
  det, också om spelet först bara är för en: det är svårt att göra ett färdigt spel gemensamt efteråt.
- `vy_rules::wire!` skriver och läser en struct eller en enum. Ett fält som glöms går inte att bygga.
- `vy_rules::room!(rules::Game, 4);` är hela regelmodulen.
- Sidans egen värld ligger före rummets och är en gissning. Ge belöningar, spara och spela ljud som inte får upprepas ur
  `table.news()`, som är rummets ord och kommer en gång var.
- Den som går ut och in får tillbaka det `leaves` sparade. Annars får någon full hälsa genom dörren.

Resten av delen är hur Arena gör. Den räknar ut *när* något händer i stället för att stega, och det passar ett skjutspel
med många rum på en server. Välj det bara när du måste.

- **En regelcrate, två mål.** Arenas regler kompileras både in i sidan och till en egen
  regelmodul: wasm utan importer, `no_std`, som servern kör med bränsle och ett minnestak
  (`modules/arena/room`). Servern kräver sex exporter: `room_abi`, `room_alloc`, `room_open`,
  `room_join`, `room_sync` och `room_leave`; `room_info` och `room_who` får saknas (tabellen i del 9).
  Håll tillståndet i fasta fält, utan att allokera i varje steg, så hålls rummets kostnad nere.
- **Vem en spelare är.** Tro inte på ett namn eller ett nummer som sidan skickar. Med `room_who` säger servern
  vem det är, kontrollerat med spelarens Vy-ID (del 9, "Vem en spelare är").
- **Inmatning med nummer och tid.** Sidan skickar varje sak spelaren gör med ett löpnummer och
  rummets tid, så som sidan räknar den ur rummets svar: med sidans egen klocka kan rummet inte
  jämföra. Rummet tar det som är nytt och låter ett drag gälla från när det gjordes, högst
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
  server, med fältet `fetch = [{url, status, hex}]` i fallet, och klienten jämför bilden med en
  guldbild.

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

Ett litet spel, **Undan**, från en tom katalog till en sida som går: stenar faller, och spelaren
går åt sidan med piltangenterna. Koden nedan är hela sidan. Ett test i repot bygger den till wasm,
kör den i klienten och kör dess egna tester, så den är rätt för den version handboken hör till.
Kommandona är de i förordet och i del 1.

1. **Projektet.** `vy-dev new undan` gör katalogen `undan` med en crate (`src/lib.rs`), ett
   manifestutkast (`manifest.json`) och en `CLAUDE.md`. Ersätt `src/lib.rs` med koden nedan.
2. **Världen först.** Modulen `world` i koden är spelets regler: ren Rust utan `vy-sdk`, i
   heltal och med ett fast steg om 4 ms. Den får vad spelaren håller i varje steg och vet inget
   om bilder eller klockor. Dess tester (längst ner) visar att samma frö och samma tangenter ger
   samma värld, och att världen tar lika många steg hur bilderna än kommer. Kör `cargo test`.
   Växer världen, flytta den till en egen crate i projektets `[workspace]`, som Arena gör med
   `members = ["rules", "room"]` och `arena-rules = { path = "rules" }`.
3. **Sidan ritar världen.** `frame` samlar `dt_ms`, tar hela steg och ritar banan, stenarna och
   spelaren med `Frame::rect`, och tiden med `Frame::text` och en nod i det semantiska trädet.
   `request_frame` ber om nästa bild så länge spelet pågår. Bygg och titta:
   `cargo build --release --target wasm32-unknown-unknown`, sedan
   `vy-cli check-abi target/wasm32-unknown-unknown/release/undan.wasm` och
   `vy-cli render target/wasm32-unknown-unknown/release/undan.wasm --out preview.png --size
   800x600 --frames 60 --grant ime`. Bilden ska visa den gula spelaren nere i en mörkblå bana
   och raden "Undan: 0 s" överst.
4. **Styrningen.** `key_down` frågar vilka tangenter som hålls, varje bild; `event` tar
   Mellanslag när spelet är slut och svarar `true` på tangenter så att en bild ritas.
5. **Manifestet.** Mallens utkast säger `"abi": "1.0"`, vilket räcker för Undan: sätt det till
   den högsta ABI sidan använder (`check-abi` säger vilken), annars vägrar `vy-dev build`.
   `memory_max` är minnet i sidor om 64 KB; mallen ger 32 (2 MB), Hopp 3D har 512 och Arena 192.
   Ska sidan spara något, som det bästa resultatet eller egna tangenter, be om `storage`
   (`"storage": {"quota_kb": 512}` under `capabilities`) och använd `state_put` och `state_get`
   (del 2, avsnitt 4).
6. **Paketet.** `vy-dev build` prövar utkastet mot modulen och gör ett signerat paket, och
   `vy-dev serve` visar sidan i klienten medan du bygger. Att publicera för andra står i
   förordet och i del 1.
7. **Därefter, efter behov.** 3D-lagret och modeller som byggs lite i taget (avsnitt 4 och
   del 4), ljud vid händelserna (avsnitt 6), rum när flera ska spela (avsnitt 7 och del 9,
   med `advance` mot `advance_by_ticks` från början), bottar om ett rum ska gå att spela ensam,
   och konformansfall för det som ska se ut på ett visst sätt (avsnitt 8).

<!-- exempel: undan/src/lib.rs -->
```rust
//! Undan: ta dig undan stenarna som faller. Vänster och höger (eller A och
//! D) flyttar, Mellanslag börjar om när en sten har träffat.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use vy_sdk::event::key;
use vy_sdk::key_down;
use vy_sdk::prelude::*;

/// Världen: ren Rust utan vy-sdk, i heltal, ett fast steg i taget. Den
/// vet inget om bilder, tangenter eller klockor; den får vad spelaren
/// håller i varje steg. I ett större spel blir den en egen crate.
mod world {
    /// Ett steg är 4 ms, hur bilderna än kommer.
    pub const STEP_MS: i32 = 4;
    /// Längder i tusendels punkt; banan är 400 × 600 punkter.
    pub const U: i32 = 1_000;
    pub const W: i32 = 400 * U;
    pub const H: i32 = 600 * U;
    /// En sten och spelaren är lika stora, och spelaren står här.
    pub const SIZE: i32 = 24 * U;
    pub const PLAYER_Y: i32 = H - 2 * SIZE;
    /// Spelaren går 300 punkter i sekunden: 1,2 punkter per steg.
    const RUN: i32 = 1_200;
    const MOST: usize = 32;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Stone {
        pub x: i32,
        pub y: i32,
        pub fall: i32,
    }

    /// Vad spelaren håller i ett steg.
    #[derive(Clone, Copy, Default)]
    pub struct Keys {
        pub left: bool,
        pub right: bool,
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct World {
        pub x: i32,
        stones: [Stone; MOST],
        n: usize,
        pub steps: u32,
        pub over: bool,
        seed: u32,
    }

    impl World {
        /// En ny värld. Slumpen är världens egen, ur fröet: samma frö och
        /// samma tangenter ger samma värld.
        pub fn new(seed: u32) -> World {
            World {
                x: (W - SIZE) / 2,
                stones: [Stone { x: 0, y: 0, fall: 0 }; MOST],
                n: 0,
                steps: 0,
                over: false,
                seed: seed.max(1),
            }
        }

        pub fn stones(&self) -> &[Stone] {
            &self.stones[..self.n]
        }

        /// Hela sekunder som spelaren har klarat sig.
        pub fn seconds(&self) -> u32 {
            self.steps * STEP_MS as u32 / 1_000
        }

        fn next(&mut self) -> u32 {
            let mut s = self.seed;
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            self.seed = s;
            s
        }

        pub fn step(&mut self, k: Keys) {
            if self.over {
                return;
            }
            self.steps += 1;
            let dx = i32::from(k.right) - i32::from(k.left);
            self.x = (self.x + dx * RUN).clamp(0, W - SIZE);
            // Stenarna faller; de som är nedanför banan är borta.
            let mut kept = 0;
            for i in 0..self.n {
                let mut s = self.stones[i];
                s.y += s.fall;
                if s.y < H {
                    self.stones[kept] = s;
                    kept += 1;
                }
            }
            self.n = kept;
            // En ny sten allt oftare, och allt fortare.
            let every = 150u32.saturating_sub(self.steps / 100).max(40);
            if self.steps % every == 0 && self.n < MOST {
                let x = (self.next() % (W - SIZE) as u32) as i32;
                let fall = 800 + (self.steps / 50) as i32;
                self.stones[self.n] = Stone { x, y: -SIZE, fall };
                self.n += 1;
            }
            let x = self.x;
            self.over = self.stones().iter().any(|s| {
                s.x < x + SIZE && x < s.x + SIZE && s.y < PLAYER_Y + SIZE && PLAYER_Y < s.y + SIZE
            });
        }
    }
}

const BG: Color = Color::rgb(0x12, 0x16, 0x20);
const FIELD: Color = Color::rgb(0x1E, 0x26, 0x36);
const STONE: Color = Color::rgb(0x9A, 0xA4, 0xB4);
const PLAYER: Color = Color::rgb(0xF2, 0xC1, 0x4E);
/// D har inget namn i `vy_sdk::event::key`; dess kod (USB HID).
const KEY_D: i32 = 0x07;

struct Game {
    window: Window,
    world: world::World,
    /// Millisekunder som ännu inte blivit ett steg.
    left_over: i32,
    rounds: u32,
    text: StyleId,
}

impl Game {
    fn keys() -> world::Keys {
        world::Keys {
            left: key_down(key::LEFT) || key_down(key::A),
            right: key_down(key::RIGHT) || key_down(KEY_D),
        }
    }

    /// Banan i fönstret: skalad så att den får plats, i mitten.
    fn field(&self) -> (Rect, f32) {
        let (w, h) = (world::W as f32, world::H as f32);
        let k = ((self.window.width - 32.0) / w)
            .min((self.window.height - 32.0) / h)
            .max(0.0);
        let r = Rect::new(
            (self.window.width - w * k) / 2.0,
            (self.window.height - h * k) / 2.0,
            w * k,
            h * k,
        );
        (r, k)
    }
}

impl App for Game {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Self {
            window,
            world: world::World::new(7),
            left_over: 0,
            rounds: 0,
            text: text_style(Font::Sans, 20.0, 600, Color::rgb(0xFF, 0xFF, 0xFF))?,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // Fasta steg: samla tiden och ta hela steg, högst en kvarts sekund
        // åt gången (efter en paus hoppar världen inte iväg).
        self.left_over += dt_ms.clamp(0, 250);
        let keys = Self::keys();
        while self.left_over >= world::STEP_MS {
            self.world.step(keys);
            self.left_over -= world::STEP_MS;
        }
        let (field, k) = self.field();
        let at = |x: i32, y: i32| (field.x + x as f32 * k, field.y + y as f32 * k);
        let size = world::SIZE as f32 * k;
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            BG,
        )?;
        f.rect(field, 8.0, FIELD)?;
        for s in self.world.stones() {
            let (x, y) = at(s.x, s.y.max(0));
            let h = size.min(field.y + field.h - y);
            if h > 0.0 {
                f.rect(Rect::new(x, y, size, h), 4.0, STONE)?;
            }
        }
        let (x, y) = at(self.world.x, world::PLAYER_Y);
        f.rect(Rect::new(x, y, size, size), 6.0, PLAYER)?;
        let says = if self.world.over {
            format!(
                "Träffad efter {} s. Mellanslag börjar om.",
                self.world.seconds()
            )
        } else {
            format!("Undan: {} s", self.world.seconds())
        };
        let line = Rect::new(field.x + 12.0, field.y + 12.0, field.w - 24.0, 28.0);
        f.text(line.x, line.y, line.w, self.text, &says)?;
        f.sem.node(Role::Text, line, &says)?;
        // Ett spel ritar varje bild, inte bara när något händer.
        if !self.world.over {
            request_frame();
        }
        Ok(())
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::KeyDown {
                code: key::SPACE,
                repeat: false,
                ..
            } if self.world.over => {
                self.rounds += 1;
                self.world = world::World::new(7 + self.rounds);
                self.left_over = 0;
                true
            }
            Event::KeyDown { .. } | Event::KeyUp { .. } => true,
            _ => false,
        }
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Game);

#[cfg(test)]
mod tests {
    use super::world::{Keys, World, STEP_MS};
    use super::*;
    use vy_sdk::mock;

    /// Samma frö och samma tangenter ger samma värld, steg för steg.
    #[test]
    fn the_world_is_the_same_every_time() {
        let run = || {
            let mut w = World::new(3);
            for n in 0..5_000u32 {
                w.step(Keys {
                    left: n % 700 < 300,
                    right: n % 900 > 600,
                });
            }
            w
        };
        assert_eq!(run(), run());
    }

    /// Hur bilderna än kommer tar världen lika många steg: en bild om
    /// 400 ms och hundra om 4 ms ger samma värld.
    #[test]
    fn frames_of_any_length_make_the_same_steps() {
        let window = Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        };
        mock::reset();
        let mut one = Game::init(window, 0).unwrap();
        mock::run_frame(&mut one, 200).unwrap();
        mock::run_frame(&mut one, 200).unwrap();
        let mut many = Game::init(window, 0).unwrap();
        for _ in 0..100 {
            mock::run_frame(&mut many, STEP_MS).unwrap();
        }
        assert_eq!(one.world, many.world);
        assert_eq!(one.world.steps, 100);
    }

    /// Höger hållen flyttar spelaren åt höger, och den stannar vid kanten.
    #[test]
    fn right_held_goes_right() {
        let window = Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        };
        mock::reset();
        let mut game = Game::init(window, 0).unwrap();
        let from = game.world.x;
        mock::with(|h| h.keys_down.push(key::RIGHT));
        for _ in 0..60 {
            mock::run_frame(&mut game, 16).unwrap();
        }
        assert!(game.world.x > from);
        assert!(game.world.x <= world::W - world::SIZE);
    }
}
```
