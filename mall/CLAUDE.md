# min-sida – en Vy-sida

Du bygger en sida för **Vy**: en WebAssembly-modul som ritar sig själv genom ett litet värd-API.
Ingen HTML, ingen CSS, ingen JavaScript. Sidan är `src/lib.rs`, byggd på `vy-sdk`;
`manifest.json` beskriver den (namn, sammanfattning, capabilities, resurser, reservtext).
Allt du behöver för en vanlig sida står i den här filen: du behöver inget från nätet och ska inte hämta något.
Hela SDK:t ligger i `vy/` i projektet (inte i ett som gjordes med `--sdk`): slå upp en funktion där när du undrar, men ändra inget i mappen.
Undantaget är ett spel eller en 3D-sida på en egen sajt ("Ut på nätet" nedan), när du når nätet.

## Loopen

1. Ändra `src/lib.rs` (och `manifest.json` om sidan behöver capabilities eller resurser).
2. `cargo build --release --target wasm32-unknown-unknown`
3. `vy-cli check-abi target/wasm32-unknown-unknown/release/min_sida.wasm`
4. `vy-cli render target/wasm32-unknown-unknown/release/min_sida.wasm --out preview.png --size 800x600 --grant ime --dump-semantic semantic.json`
   – `--grant` med de capabilities manifestet begär (`ime,net,storage`, …) och en
   `--resource <fil>` per resurs i manifestets ordning. `--size 400x700 --out preview-smal.png`
   prövar en smal vy.
5. Titta på `preview.png` (läs bilden) och `semantic.json`. Rätta och börja om från 1.
6. `vy-dev build` kontrollerar manifestet mot modulen och skriver det signerade paketet.

`cargo test` kör sidans egna tester nativt mot SDK:ts mock (ingen wasm-motor behövs).
Står `CARGO_TARGET_DIR` i miljön ligger modulen där i stället för under `target/`.
`vy-dev serve`, som den som startade dig kör, bygger om när du är klar och visar sidan på
`vy://localhost:8080/min-sida`; du behöver inte starta något själv.

Du kör utan någon att fråga. Bash är begränsat till `cargo`, `vy-cli`, `vy-dev build` och `ls`;
filverktygen når bara den här katalogen. Avsluta med två meningar om vad du ändrade.

## Regler

- `#![no_std]` + `alloc` (`#![cfg_attr(not(test), no_std)]` så att `cargo test` fungerar).
  Bara `vy-sdk` som beroende; lägg inte till crates.
- Deterministisk: samma indata och fönster ger samma display list, byte för byte. Tid och slump
  bara via `now_ms` och `random`; inga egna klockor, inga statiska räknare som överlever en frame
  utan att vara tillstånd i sidan.
- Layout och tillstånd lever i modulen: en `layout()`-funktion räknar rektanglarna ur fönstret;
  `frame` ritar dem och `event` träfftestar mot samma rektanglar. Det finns ingen layoutmotor;
  `ui::Column`, `ui::Row` och `ui::split` staplar rektanglar.
- Använd komponenterna i `vy_sdk::ui` (textfält, knappar, kryssrutor, radioknappar, slider, lista,
  rullning) i stället för att rita egna kontroller; se *Komponenter* nedan.
- En semantisk nod (`f.sem.node`) för varje synlig text och kontroll, registrerad varje frame i
  ritordning, även utanför fönstret. Fokus ägs av värden: Tab når aldrig sidan, `Event::Focus`
  säger vilken nod som har fokus och sidan ritar ringen själv. Ett nod-id sidan väljer är negativt
  (`node_with_id(-1, …)`); välj fasta id för kontroller.
- Capabilities bara genom manifestet: `"capabilities": {"ime": {}, "net": {"origins":
  ["https://api.example"]}, "storage": {"quota_kb": 512}}`. Ett anrop utan beviljad capability ger
  `Err(VyError::Denied)` och sidan ska fortsätta fungera (visa det, krascha inte). `vy-cli render`
  nekar `fetch_begin` och lagring om du inte ger `--grant`, och även då svarar inget nät.
- `ime` i manifestet så snart sidan har ett textfält (`ui::TextBox`, `Role::Textbox`); startsidan
  begär det redan. Fältet sköter `ime_begin`/`ime_end` och `Event::TextInput` själv.
- Mät text med `text_measure` före ritning så att block följer på varandra; `max_w <= 0` betyder
  ingen radbrytning. `f.text` returnerar storleken på det som ritades.
- En panik stoppar sidan. Returnera `Err` och hantera `Err` från SDK:t i stället.
- Rör inte `[profile.release]` i `Cargo.toml`: paketet ska vara litet (sikta under 300 KB).

## Klart när

- `cargo build --release --target wasm32-unknown-unknown` går utan varningar.
- `vy-cli check-abi` slutar med `ABI 1.0: OK`. Ritar sidan sprites (`Frame::sprite`) står det
  `ABI 1.1: OK`, och då ska `manifest.json` säga `"abi": "1.1"`; låser den musen står det
  `ABI 1.2: OK` och `"abi": "1.2"`. `vy-dev build` vägrar annars.
- `vy-cli render` skriver bilden utan fel i loggen (raderna på stderr), och bilden visar det
  uppdraget bad om, i både 800x600 och 400x700.
- `semantic.json` har en nod för varje synlig text och kontroll.
- `vy-dev build` går igenom: manifestet beskriver modulen (`memory_max`, resurser, capabilities).
- `cargo test` är grönt.

## Ut på nätet

`Dockerfile` gör projektet till en egen sajt på en värd som bygger en sådan, till exempel Railway: en
push bygger sidan, kontrollerar den som `vy-dev build` och visar den i webbläsaren på `/webb/min-sida` och
i VyberWeb på `/min-sida`. Går bygget inte igenom ligger den förra versionen kvar. Saknar datorn `vy-dev`
och `vy-cli` är värdens bygge kontrollen: kör `cargo build` och `cargo test` före varje push. SDK:t i `vy/` och
`ARG VY` i `Dockerfile` är samma commit: `vy-dev upgrade` byter båda. Nycklar (`*.key`)
hör aldrig hemma i repot. Mer står i `docs/RAILWAY.md` i Vy:s repo.

En sida får använda allt som finns: vatten, väder och figurer med skelett i 3D (ABI 1.6 och 1.9), handkontroll
(1.9), ljud med plats och musik i lager (1.10), rum för flera spelare och sparat per konto. Det står i Vy:s bygghandbok, `docs/BYGGHANDBOK-NY.md`, på den commit som står i
`vy/LAS-MIG.md`: `https://github.com/hammandevab/vy/blob/<commit>/docs/BYGGHANDBOK-NY.md`. Läs den när
uppdraget är ett spel eller en 3D-sida. VyberWeb visar ABI 1.6–1.10 från v0.9.0; en webbläsare på en egen sajt
visar dem redan.

## Komponenter (`vy_sdk::ui`)

Allt finns i `vy_sdk::ui`; importera det sidan använder, t.ex. `use vy_sdk::ui::{self, Button, Input, Label, TextBox, Theme};`
(en import som inte används är en varning, och bygget ska gå utan varningar).

| Komponent | Nod | Gör |
| --- | --- | --- |
| `TextBox::new(id)`, `TextBox::multiline(id)` (typ `TextBox<Multiline>`) | `text` (fältets namn) + `textbox` | markör, markering (Skift, pekaren), Ctrl+A/C/X, inklistring, IME, radbrytning; `.text()`, `.set_text()`, `.with_max_len(n)`; `draw(f, r, &theme, Label::shown(etikettens_rektangel, "Namn"), platshållare)` för en etikett sidan ritar, `Label::hidden("Sök")` för ett namn som inte ritas |
| `Button::new(id)`, `Button::secondary(id)` | `button` | tryck, Enter, mellanslag |
| `Checkbox::new(id, checked)` | `checkbox` | tryck, mellanslag; `.checked` |
| `RadioGroup::new(first_id, n, selected)` | `radio` × n (id `first`, `first − 1`, …) | tryck, mellanslag; `.selected` |
| `Slider::new(id, min, max, value)` | `slider` ("Volym: 40") | dra, pilar, Page Up/Down, Home/End; `.value()` |
| `List::new(row_h)` | `list` + `listitem` per rad | ritar bara raderna i bild; pilar, Enter; `.selected()` |
| `ScrollView::new()` | – | klipper, hjul, tangenter, dragbar list; `.offset()`, `.reveal(r, vy, höjd)` |
| `Column::new(område, marginal, mellanrum)`, `Row::new(…)`, `ui::split::<N>(område, mellanrum)` | – | `next(h)`/`next(w)` ger nästa rektangel, `height()` vad ett kort behöver |

- Ett tema, byggt i `init`: `Theme::new()?` (ljust, svenska tillståndsord, 16 px). Andra färger:
  `Theme::custom(Palette { accent: …, ..Palette::LIGHT }, Font::Sans, 16.0)?`; `theme.words = Words::EN`.
- Samma form för alla: `x.draw(f, rektangel, &theme, …)` i `frame`,
  `x.event(&mut ui, rektangel, &theme, …) -> Response` i `event`, med samma rektangel.
  `List` tar raderna (`&items[..]` eller en egen `impl Rows`), `ScrollView` innehållets höjd.
- I `App::event`: `let mut ui = Input::new(event);`, ge `&mut ui` till varje komponent – inre före
  yttre (en lista eller ett fält i en `ScrollView` före den) – och returnera `ui.redraw()`. En
  komponent som använder en pekar-, tangent- eller texthändelse tar den; fokus tas aldrig. Sidans
  egna tangenter: `ui.unhandled()`.
- `Response`: `.activated()` (knapp, Enter i ett enradsfält, öppnad rad), `.changed()`, `.redraw()`.
- Fasta negativa id för allt fokuserbart (`-1`, `-2`, …) i den ordning Tab ska gå. Komponenten
  ritar sin fokusring själv.
- `List` och `ScrollView` har ingen fokuserbar roll: de tar tangenter efter ett tryck i dem, eller
  efter `set_active(true)`. När Tab flyttar fokus till en kontroll utanför bild i en `ScrollView`:
  `scroll.reveal(rektangel, vy, höjd)`.
- Rita ett fälts etikett själv ovanför med `f.text` och registrera den som `Role::Text`, före fältet.
- `ScrollView::draw` tar en closure; eftersom den är `Copy`: `let mut s = self.scroll;
  s.draw(f, vy, &t, höjd, |f| self.draw_content(f, &l))?; self.scroll = s;`.

## Determinism och budget

- Samma modul, indata och fönster ger samma display list, byte för byte. Tid bara via `now_ms()`
  och `dt_ms`, slump bara via `random()`; ingen `HashMap`, inga globala räknare.
- `frame` har 8 ms logisk tid, och värdens textformning räknas in; rasteriseringen av listan har
  samma budget räknad i pixlar. Rita bara det som syns, mät inte samma text många gånger per frame,
  sätt tak på listor och fält. `vy-dev build` varnar för en sida över budgeten och skriver sist hur
  mycket som är kvar till varje gräns (`room left: …`). Ta en varning där när den kommer.

## Vanliga misstag

| Misstag | Följd | Rätt |
| --- | --- | --- |
| Textfält utan `"ime": {}` i manifestet | sidan avvisas av konformanssviten; IME nekas | begär `ime` |
| Bild utan `w`/`h` i manifestet, eller fel storlek | manifestet valideras inte, bilden avvisas (`E_RESOURCE`) | bildens verkliga storlek i pixlar |
| Glömd semantisk nod | texten finns inte för skärmläsare, sök och markering | `f.sem.node(…)` för varje text; komponenterna för kontroller |
| Automatiskt id på en kontroll | fokus hamnar fel när en nod läggs till före | fasta negativa id |
| Obegränsad allokering per frame | minnet tar slut, budgeten spricker | tak på data, rita bara det som syns |
| `event` returnerar `false` efter en ändring | ingen ny bild | `ui.redraw()`, eller `true` när sidan ändrat något |
| `request_frame()` utan animation | sidan bränner CPU | bara medan något rör sig |
| `unwrap` och panik | fliken stoppas | returnera och hantera `Err` |
| Layout räknad på två ställen | träffytor och ritning glider isär | en `layout()` |

## API i korthet

`use vy_sdk::prelude::*;` ger `App`, `Window`, `Frame`, `Event`, `Modifiers`, `Capability`,
`Role`, `NodeId`, `Sem`, `Rect`, `Size`, `Color`, `Font`, `StyleId`, `ResourceId`, `Fit`, `Path`,
`VyError`, `Level`, `log`, `request_frame`, `text_style` och `text_measure`. Resten importeras
med namn: `use vy_sdk::{fetch_begin, fetch_poll, fetch_read, Method, state_get, state_put};`.

- `trait App`: `fn init(window: Window, abi_minor: i32) -> Result<Self, VyError>`,
  `fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError>`,
  `fn event(&mut self, event: Event<'_>) -> bool` (sant = rita om),
  `fn resize(&mut self, window: Window)`, `fn suspend(&mut self) -> i32` (valfri).
  `vy_sdk::export!(Typ);` sist i filen. `Window { width, height, scale }` i logiska pixlar.
- `Frame`: `rect(r, radius, color)`, `text(x, y, max_w, style, text) -> Size`,
  `image(r, ResourceId(i), Fit::Cover | Fit::Contain | Fit::Stretch)`, `path(&Path, color,
  stroke_w)` (`Path::new().move_to(x, y).line_to(x, y).quad_to(cx, cy, x, y).close()`),
  `clip_push(r, radius)`/`clip_pop()` eller `clipped(r, radius, |f| …)`, `group(role, r, text,
  |f| …)`, och `f.sem`: `node(role, r, text) -> NodeId`, `node_with_id(id, role, r, text)`,
  `begin`/`end`.
- `Role`: `Text`, `Heading`, `Link`, `Button`, `Textbox`, `Checkbox`, `Radio`, `List`,
  `ListItem`, `Image`, `Table`, `Row`, `Cell`, `Nav`, `Main`, `Region`, `Dialog`, `Menu`,
  `MenuItem`, `Tab`, `TabPanel`, `Progress`, `Slider`, `Separator`.
- `Event`: `PointerMove { x, y, buttons, modifiers }`, `PointerDown { x, y, button, modifiers }`,
  `PointerUp { … }`, `PointerLeave`, `Scroll { dx, dy, lines, modifiers }`,
  `KeyDown { code, modifiers, repeat }`, `KeyUp { code, modifiers }` (`code: i32`, `vy_sdk::event::key`), `TextInput { text }`,
  `ImeCompose { text, caret }`, `Focus { node, gained, keyboard }`,
  `FetchDone { request, status, bytes }`, `Visibility { visible }`,
  `PointerLock { locked, why }`, `PointerDelta { dx, dy, buttons, modifiers }` (ABI 1.2),
  `IdSigned { request, assertion }` (ABI 1.4),
  `MsgDone`, `MsgSent`, `MsgSize` och `MsgShow` (Brev, ABI 1.7 och 1.8), `Pad` (handkontroll, ABI 1.9),
  `Budget { used_ms, allowed_ms, last_warning }`, `Capability { cap, granted }`,
  `Unknown { kind, a, b, c, d }`. Tangentkoder (USB HID) i `vy_sdk::event::key`: `ENTER`,
  `ESCAPE`, `BACKSPACE`, `SPACE`, `DELETE`, `HOME`, `END`, `PAGE_UP`, `PAGE_DOWN`, `LEFT`,
  `RIGHT`, `UP`, `DOWN`.
- Text: `text_style(Font::Sans | Serif | Mono | Ui | Emoji | Resource(i), size_px, weight,
  color) -> StyleId` (vikt 1–1000, 400 normal, 700 fet), `text_measure(style, max_w, text) ->
  Size { w, h }`, `text_caret(style, text, byte_offset) -> (x, y)`;
  `f.text_centred(r, style, text)` ritar en rad mitt i en rektangel.
- Tal som text utan `format!` (som kostar modulen omkring 4 KB): `vy_sdk::num::push_int(&mut s,
  v)` och `push_decimal(&mut s, v, decimaler, ',')` för fixtal (`1995` med två decimaler blir
  `19,95`).
- Färg och geometri: `Color::rgb(r, g, b)`, `Color::rgba(r, g, b, a)`; `Rect::new(x, y, w, h)`
  med `right()`, `bottom()`, `contains(x, y)`, `inset(d)`, `offset(dx, dy)`;
  `vy_sdk::math::{floor, round, ceil, snap}`.
- Livscykel: `abi_version()`, `log(Level::Debug | Info | Warn | Error, text)`,
  `request_frame()` (nästa frame utan händelse, för animation), `exit(code)`,
  `now_ms() -> i64`, `random(&mut buf)`, `key_down(code) -> bool`.
- Inmatning (`ime`): `ime_begin(rect)`, `ime_end()`.
- Muslåsning (ABI 1.2, ingen capability): `pointer_lock(true)` när sidan hanterar ett klick eller
  en tangent som trycks ned (inte när den släpps); svaret kommer som `Event::PointerLock`, och
  medan musen är låst kommer rörelsen som `Event::PointerDelta`, en summa före varje frame. Escape släpper alltid.
  `pointer_lock(false)` släpper. En sida som låser musen ska ha `"abi": "1.2"` i manifestet.
- Ljud (ABI 1.3, i klienten från v0.6.0; ingen capability):
  `vy_sdk::snd::sample(&pcm, rate) -> SoundId` gör ett ljud av en kanal `i16`-prover som sidan
  själv räknat fram, `snd::play(id, left, right, pitch)` spelar det en gång (styrka 0–1 per kanal,
  takt 0,25–4), `snd::drop_sound(id)` släpper det. Inget hörs före ett tryck i sidan
  (`VyError::Gesture`) och bara medan fliken visas i ett fönster med fokus. Manifestet ska ha
  `"abi": "1.3"`.
- Identitet (ABI 1.4, från v0.7.0; capability `identity`): `vy_sdk::id::sign(&question) ->
  Result<i32, VyError>` ber klienten intyga för sidans server vem användaren är, över en fråga
  (1–1 024 byte) som servern har gjort. Fråga när sidan startar: den som har sagt ja förut får
  sitt intyg utan att trycka. `Err(VyError::Gesture)` betyder att klienten måste fråga
  användaren: visa då en knapp och fråga igen från dess klick (ett tryck räcker till en fråga).
  Svaret kommer som `Event::IdSigned { request, assertion }`, där `assertion` är `Ok(bytes)` att
  skicka till servern eller `Err(VyError::Denied | Net | Oom)`. Sidan kan inte pröva intyget;
  det gör servern.
  I en webbläsare visas "Logga in" bara för en sida som når sin egen server: begär både
  `identity` och `net`, och ha i modulen ett block på 128 byte som börjar `VY-SITE-ORIGIN ` (`ORIGIN` i
  `modules/arena/src/lib.rs` i Vy:s repo visar hur), så skriver `vy-dev host` in sajtens adress när den startar.
  Namnet står i intyget (`vy_sdk::id::said`), och `/_vy/keep/<sida>/` sparar åt den som är inloggad
  (`docs/identitet/README.md`, "Det en sida sparar").
- Ljus och glas i 3D-lagret (ABI 1.5, från v0.9.0; ingen capability): efter `Frame::scene` och
  alla `Frame::mesh`, i den ordningen, högst en `Frame::look(&m3::Look { exposure, bloom,
  bloom_from, haze })` (bilden i linjärt ljus, med glöd och tonkurva; färgerna räknas då som
  linjära), högst 16 `Frame::light(&m3::Light { at, color, reach })` (punktljus, färg 0–64) och
  sedan `Frame::glass(model, &m3::Glass::new(matrix, opacity))` (genomskinligt, eller med
  `additive: true` adderat, som eld; längst bort först). En `LOOK` kostar två enheter per pixel, och
  ett ljus gör det det når en fjärdedel dyrare. Manifestet ska ha `"abi": "1.5"`.
- Nät (`net`): `fetch_begin(Method::Get | Post | Put | Delete, url, body) -> Request`;
  svaret kommer som `Event::FetchDone`, därefter `fetch_poll(req)` (1 = klart) och
  `fetch_read(req, &mut buf) -> usize` tills 0; `fetch_cancel(req)`. Bara origins i manifestet.
- Lagring (`storage`): `state_put(key, bytes)`, `state_get(key, &mut buf) -> usize` (hela
  längden; `Err(VyError::Resource)` om nyckeln saknas), `state_delete(key)`.
- Navigering: `navigate(url, replace)` (`vy://` eller `https://`), `link_register(id, rect, url)`
  varje frame för en klickbar länk.
- Urklipp (`clipboard`): `clipboard_read(&mut buf)`, `clipboard_write(text)`.
- Komponenter: `vy_sdk::ui` (se *Komponenter* ovan) – `Theme`, `Palette`, `Words`, `Input`,
  `Response`, `TextBox` (radläget `Lines`: `OneLine` som standard, `Multiline`), `Button`
  (`ButtonKind`), `Checkbox`, `RadioGroup`, `Slider`, `List`, `Rows`, `ScrollView`, `Column`, `Row`,
  `split`, `CONTROL_H` (40, höjden på ett fält eller en knapp).
- Nativa tester: `vy_sdk::mock::reset()`, `mock::run_frame(&mut sida, dt) -> Result<u32, _>`
  (antal opkoder), `mock::with(|h| h.sem …)` för trädet; `h.caps.storage = true` med flera
  beviljar capabilities i mocken; `mock::as_copy_gesture(|| …)` kör en händelse under
  kopieringsgesten (Ctrl+C).

## vy-sdk

Det här är SDK:ts README, som den såg ut när `vy-dev` byggdes.

# vy-sdk

Modulsidans SDK: en Vy-sida är en `struct` som implementerar `App`, och `vy_sdk::export!` genererar
de sex exporterna i SPEC-5.1 runt den. `vy_sdk::ui` har färdiga komponenter – textfält, knappar,
kryssruta, radiogrupp, slider, lista, rullning och layoutstackar – se *Komponenter* nedan; guiden
`docs/SDK.md` går igenom en hel sida från början. Alla 32 importer i namnrymden `vy` (SPEC-5.2) finns som
typade funktioner – en per import, inga alias (SPEC-2.1.1) – med statuskoder som `Result<_, VyError>`.
Sedan v0.3 returnerar varje import som kan misslyckas sin kod (SPEC-5.3.1), så ett `Err` från
`Frame::rect`, `ime_begin`, `link_register`, `random` med flera är värdens svar, inte bara SDK:ts
egen kontroll.

- `#![no_std]` + `alloc`. På `wasm32-unknown-unknown` är bindningarna riktiga importer, och SDK:t
  bidrar med allokator (`heap`), `vy_alloc`-arena (`arena`) och `panic_handler`. Nativt går samma
  anrop till `mock::MockHost`, så sid- och SDK-logik enhetstestas utan wasm-motor.
- `Frame` är display listen för ett `vy_frame`: den finns bara mellan `dl_begin` och `dl_end`
  (SPEC-5.3.2) och säger nej lokalt till det värden skulle neka – 65 537:e opkoden (SPEC-6.1.6),
  33:e klippet (SPEC-6.1.4), text över 65 535 byte (SPEC-9.3.2) – så sidan ser felet före loggen.
  `Frame::text` returnerar `Size` (bredd och höjd, SPEC-5.2.4); `Frame::clip_push(r, radius)` och
  `Frame::clipped(r, radius, |f| …)` klipper till en rektangel med hörnradie (SPEC-5.2.3).
  `Frame::text_centred(r, style, text)` mäter en rad och ritar den mitt i `r`: etiketten på en
  knapp, flik, cell eller bricka som sidan ritar själv.
- `Frame::sem` bygger det semantiska trädet medan du ritar (SPEC-10.1.1): `node(Role::Heading, r, text)`
  för varje nod (ett sätt, SPEC-2.1.1), `node_with_id` för ett id sidan väljer, `begin`/`end` eller
  `f.group(Role::Main, …, |f| …)` för nästning.
  Automatiska id är positiva; ett id sidan väljer med `node_with_id` är negativt (SPEC-5.2.13).
  Registrera hela trädet varje frame: värden äger fokus och går Tab-ordningen ur trädets
  fokuserbara noder (SPEC-10.3.1); sidan får `Event::Focus` och ritar ringen själv.
- Ingen layoutmotor: layouten bor i modulen (SPEC-2.1.3). Mönstret referenssidorna använder är en
  `layout()`-funktion som räknar ut rektanglarna ur fönstret, så att `event` träfftestar och `frame`
  ritar samma rektanglar – se nedan. `vy_sdk::math` har `floor`, `round`, `ceil` och `snap(v, scale)`
  (närmaste fysiska pixelgräns) för 1 px-linjer; `core` saknar dem och SDK:t drar inte in `libm`.
- `vy_sdk::num` skriver tal som text utan `core::fmt`, som kostar en modul omkring 4 KB:
  `push_int(&mut s, -1250)` lägger till ett heltal, `push_decimal(&mut s, 1995, 2, ',')` ett
  fixtal med alla sina decimaler (`19,95`). Bara heltalsaritmetik, så samma tal ger samma text
  hos varje värd. Komponenterna i `ui` använder dem; `ui::Slider` drar alltså inte in `format!`.
- `Event` avkodar `vy_event` enligt bilaga A (med `PointerLeave`); `event::key` har de vanligaste
  USB HID-koderna. Tab når aldrig en sida – värden gör `FOCUS` av den; Enter och Escape kommer
  som `KeyDown`. `dt_ms` i `App::frame` är tiden sedan föregående frame och 0 efter start och
  efter att fliken visats igen (SPEC-5.1.2).

## Exempel

```rust
#![no_std]
use vy_sdk::prelude::*;

/// Rektanglarna räknas ut på ett ställe, ur fönstret: `event` träfftestar
/// mot samma rektanglar som `frame` ritar (layout()-mönstret).
struct Layout { card: Rect, button: Rect }

struct Page { window: Window, title: StyleId, body: StyleId, clicks: u32 }

impl Page {
    fn layout(&self) -> Layout {
        let card = Rect::new(24.0, 24.0, (self.window.width - 48.0).max(0.0), 160.0);
        let button = Rect::new(card.x + 24.0, card.bottom() - 60.0, 120.0, 36.0);
        Layout { card, button }
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        // Ett fel här blir vy_init:s returvärde (SPEC-5.1.1); värden avvisar sidan.
        let title = text_style(Font::Sans, 28.0, 600, Color::rgb(0x1A, 0x1A, 0x2E))?;
        let body = text_style(Font::Sans, 16.0, 400, Color::rgb(0x5F, 0x5E, 0x5A))?;
        Ok(Self { window, title, body, clicks: 0 })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let l = self.layout();
        let area = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.rect(area, 0.0, Color::rgb(0xF5, 0xF5, 0xF0))?;
        f.rect(l.card, 12.0, Color::rgb(0xFF, 0xFF, 0xFF))?;
        f.group(Role::Main, l.card, "", |f| {
            let x = l.card.x + 24.0;
            let w = l.card.w - 48.0;
            // dl_text returnerar storleken, så nästa element följer efter (SPEC-5.2.4).
            let h = f.text(x, l.card.y + 24.0, w, self.title, "Hej från Vy")?.h;
            f.sem.node(Role::Heading, Rect::new(x, l.card.y + 24.0, w, h), "Hej från Vy")?;
            let y = l.card.y + 24.0 + h + 8.0;
            let h = f.text(x, y, w, self.body, "Klicka på knappen.")?.h;
            f.sem.node(Role::Text, Rect::new(x, y, w, h), "Klicka på knappen.")?;
            f.rect(l.button, 6.0, Color::rgb(0x1A, 0x1A, 0x2E))?;
            // En 1 px-linje på en fysisk pixelgräns, även vid skala 1,5.
            let rule_y = vy_sdk::math::snap(l.button.y - 12.0, self.window.scale);
            f.rect(Rect::new(x, rule_y, w, vy_sdk::math::snap(1.0, self.window.scale)), 0.0, Color::rgb(0xC9, 0xC2, 0xB4))?;
            f.sem.node_with_id(-1, Role::Button, l.button, "Räkna")
        })?;
        Ok(())
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::PointerDown { x, y, .. } if self.layout().button.contains(x, y) => { self.clicks += 1; true }
            Event::Focus { node, gained, .. } => node == NodeId(-1) && gained, // rita ringen
            _ => false,
        }
    }

    fn resize(&mut self, window: Window) { self.window = window; }
}

vy_sdk::export!(Page);
```

Bygg med `cargo build --release --target wasm32-unknown-unknown` (se `tools/build_modules.sh`),
kontrollera med `vy-cli check-abi` och rendera med `vy-cli render`. Referenssidor: `modules/`.

## Komponenter (`vy_sdk::ui`)

Färdiga kontroller, så att en sida inte skriver textfält, knappar, listor och rullning själv. De är
vanlig modulkod (inget nytt i ABI:t) och följer `layout()`-mönstret: sidan räknar ut rektangeln,
`draw` ritar i den och registrerar noden med rätt roll (SPEC-10.1.1), `event` träfftestar mot samma
rektangel. Regler för alla:

- **Ett tema**, byggt en gång i `init`: `Theme::new()?` registrerar fyra textstilar och mäter
  radhöjden. `Theme::custom(Palette { accent: …, ..Palette::LIGHT }, Font::Sans, 16.0)?` för andra
  färger, `Palette::DARK` för mörkt, `theme.words = Words::EN` för engelska tillståndsord.
- **Samma form överallt:** `x.draw(f, rektangel, &theme, …)` i `frame` och
  `x.event(&mut ui, rektangel, &theme, …) -> Response` i `event`, med samma rektangel.
- **Händelser genom `Input`:** `let mut ui = Input::new(event);`, ge `&mut ui` till varje komponent –
  inre före yttre – och returnera `ui.redraw()`. En komponent som använder en pekar-, rullnings-,
  tangent- eller texthändelse tar den, så att komponenter efter den inte ser den; en fokushändelse
  tas aldrig. Det ingen tog finns i `ui.unhandled()` för sidans egna tangenter.
- **`Response`:** `.activated()` (knapp tryckt, Enter i ett enradsfält, rad öppnad), `.changed()`
  (värdet ändrat), `.redraw()`.
- **Fasta negativa nod-id** för allt fokuserbart, i Tab-ordning: `TextBox::new(-1)`, `Button::new(-2)`.
  Fokus är värdens (SPEC-10.3.1); komponenten ritar ringen (SPEC-10.3.3).
- `List` och `ScrollView` har ingen fokuserbar roll (SPEC-10.3.2): de tar tangenter när de är
  *aktiva*, efter ett tryck i dem som inte gav någon nod fokus, eller efter `set_active(true)`.

En sida med ett fält och en knapp:

```rust
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Label, TextBox, Theme};

struct Page { window: Window, theme: Theme, name: TextBox, send: Button, sent: bool }

impl Page {
    fn layout(&self) -> (Rect, Rect) {
        let w = (self.window.width - 48.0).max(0.0);
        (Rect::new(24.0, 24.0, w, 40.0), Rect::new(24.0, 76.0, 120.0, 40.0))
    }
}

impl App for Page {
    fn init(window: Window, _: i32) -> Result<Self, VyError> {
        Ok(Page { window, theme: Theme::new()?, name: TextBox::new(-1), send: Button::new(-2), sent: false })
    }
    fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
        let (field, button) = self.layout();
        self.name.draw(f, field, &self.theme, Label::hidden("Namn"), "Ditt namn")?;
        self.send.draw(f, button, &self.theme, "Skicka")
    }
    fn event(&mut self, event: Event<'_>) -> bool {
        let (field, button) = self.layout();
        let mut ui = Input::new(event);
        let enter = self.name.event(&mut ui, field, &self.theme).activated();
        if self.send.event(&mut ui, button, &self.theme).activated() || enter {
            self.sent = true;
        }
        ui.redraw()
    }
    fn resize(&mut self, window: Window) { self.window = window; }
}
```

### TextBox

Ett textfält på en rad (`TextBox`) eller flera (`TextBox<Multiline>`): markör, markering med Skift
och pekaren, ord med Ctrl, Ctrl+A, Ctrl+C och Ctrl+X genom `clipboard_write` under
kopieringsgesten (SPEC-8.2.4; klipp tar bara bort texten om skrivningen lyckades), inklistring som
`TEXT_INPUT`, IME med `ime_begin`/`ime_end` när fältet får och tappar fokus. Manifestet måste begära
`ime` (SPEC-10.4.2). Noden är en `textbox` med värdet. Fältets namn är en `text`-nod som `draw`
registrerar precis före fältet, så att det finns i trädet också när fältet är tomt (platshållaren
ritas bara): `Label::shown(rektangel, "Namn")` för en etikett som sidan själv ritar i `rektangel`
med `f.text` (utan egen nod), `Label::hidden("Sök")` för ett namn som inte ritas någonstans; det
får då fältets hörn och ingen storlek. Fokuserat får fältet 2 px ram i accentfärgen.

```rust
name: TextBox::new(-1).with_max_len(200),        // byte; längre inmatning kapas
note: TextBox::multiline(-2),                     // fältets typ: TextBox<Multiline>

f.text(l.label.x, l.label.y, l.label.w, self.label, "Namn")?;   // etiketten ritar sidan
self.name.draw(f, l.name, &self.theme, Label::shown(l.label, "Namn"), "Förnamn Efternamn")?;
self.note.draw(f, l.note, &self.theme, Label::hidden("Anteckning"), "Skriv här")?;   // platshållare när tomt
let r = self.name.event(&mut ui, l.name, &self.theme);
if r.activated() { /* Enter i ett enradsfält */ }
let value: &str = self.name.text();               // set_text, select_all, selection, last_copy
```

Höjden `ui::CONTROL_H` (40) passar en rad. Ett flerradsfält bryter vid ordgränser, Enter ger ny rad,
och hjulet rullar det när pekaren är över. Radbrytningar i inmatad text – `\n`, `\r\n`, `\r` och
radskiljarna U+2028 och U+2029 – blir ett mellanslag i ett enradsfält och en ny rad i ett
flerradsfält. Text som komponeras visas understruken vid markören, i markeringens ställe om det
finns en; ett tryck i fältet eller `set_text` under en komposition avslutar den också hos värden
(`ime_end`), och nästa frame öppnar den igen.

### Button

```rust
save: Button::new(-3),                            // fylld; Button::secondary(-4) för en kontur
self.save.draw(f, l.save, &self.theme, "Spara")?;
if self.save.event(&mut ui, l.save, &self.theme).activated() { self.save(); }
```

Aktiveras av ett tryck med primärknappen (på `POINTER_DOWN`, som referenssidorna) och av Enter
eller mellanslag med fokus.

### Checkbox

```rust
news: Checkbox::new(-5, false),
self.news.draw(f, l.news, &self.theme, "Skicka nyhetsbrevet")?;  // rutan, etiketten till höger
if self.news.event(&mut ui, l.news, &self.theme).changed() { /* self.news.checked */ }
```

En etikett som inte ryms på en rad bryts, men första raden centreras som om den vore den enda och
resten hamnar utanför rektangeln: håll etiketten till en rad, eller ge kryssrutan bara den första
radens höjd och rita resten själv (känt fel, funnet av grindprovet mot v0.3.0).

Ett tryck var som helst i rektangeln eller mellanslag med fokus växlar. Nodens text får
`Words::checked` (" (markerad)") när rutan är kryssad.

### RadioGroup

```rust
const SIZES: [&str; 3] = ["Liten", "Mellan", "Stor"];
size: RadioGroup::new(-6, SIZES.len(), 1),       // id -6, -7, -8; alternativ 1 valt
self.size.draw(f, l.sizes, &self.theme, &SIZES)?; // rektangeln delas i lika höga rader
if self.size.event(&mut ui, l.sizes, &self.theme).changed() { /* self.size.selected */ }
```

Varje alternativ är en egen `radio`-nod och ett eget Tab-stopp; tryck eller mellanslag väljer.

### Slider

```rust
volume: Slider::new(-9, 0, 100, 40),              // .with_step(5) för större steg
self.volume.draw(f, l.volume, &self.theme, "Volym")?;  // nodens text "Volym: 40"
if self.volume.event(&mut ui, l.volume, &self.theme).changed() { /* self.volume.value() */ }
```

Dras med pekaren; med fokus flyttar pilarna ett steg, Page Up/Down tio, Home/End till ändarna.

### List

```rust
const CITIES: [&str; 3] = ["Stockholm", "Göteborg", "Malmö"];
list: List::new(36.0),                            // radhöjd
self.list.draw(f, l.list, &self.theme, &CITIES)?;
let r = self.list.event(&mut ui, l.list, &self.theme, &CITIES);
if r.activated() { /* Enter, eller tryck på den markerade raden: self.list.selected() */ }
```

Ritar bara raderna i bild men registrerar en `listitem` per rad (SPEC-10.1.1). Rader är allt som
implementerar `Rows` (`len`, `label` och, om en textrad inte räcker, `draw_row`); `[&str]`,
`[&str; N]` och `[String]` gör det redan (`&items[..]`). Pilar, Page Up/Down, Home/End och Enter när
listan är aktiv; hjulet och rullningslisten alltid.

### ScrollView

```rust
main: ScrollView::new(),
// layout(): lägg ut innehållet med förskjutningen avdragen och räkna dess höjd
let top = 24.0 - self.main.offset();
// frame: rita innehållet i draw (ScrollView är Copy, så closuren kan låna self)
let mut main = self.main;
main.draw(f, view, &self.theme, l.content_h, |f| self.draw_content(f, &l))?;
self.main = main;
// event: sist, efter komponenterna inuti
self.main.event(&mut ui, view, &self.theme, l.content_h);
```

Klipper till vyn och ritar en dragbar rullningslist; hjulet rullar ytan under pekaren och lämnas åt
en yttre yta vid ändarna. När värden flyttar tangentbordsfokus till en kontroll utanför bild:
`self.main.reveal(rektangel, view, l.content_h)`. I `resize`: `self.main.clamp(view, content_h)`.

### Column, Row och split

```rust
let mut c = Column::new(card, 20.0, 12.0);        // område, marginal, mellanrum
let title = c.next(32.0);
let field = c.next(ui::CONTROL_H);
let mut row = Row::new(c.next(ui::CONTROL_H), 0.0, 8.0);
let save = row.next(120.0);
let cancel = row.next(120.0);
let card = Rect::new(card.x, card.y, card.w, c.height());   // höjden kortet behöver
let [left, right] = ui::split::<2>(area, 16.0);            // lika breda kolumner
```

Hela galleriet finns i `modules/widgets`; en guide med en hel sida från början i `docs/SDK.md`.

## Testa nativt

```rust
vy_sdk::mock::reset();
let mut page = Page::init(Window { width: 800.0, height: 600.0, scale: 1.0 }, 0).unwrap();
assert_eq!(vy_sdk::mock::run_frame(&mut page, 16), Ok(6), "bakgrund, kort, två texter, knapp, linje");
vy_sdk::mock::with(|h| assert_eq!(h.sem.len(), 4, "main, heading, text, button"));
```

`Frame` kan bara skapas av exportlimmet (och av `mock::run_frame` nativt), så en display list
utanför `vy_frame` går inte att skriva från Rust (SPEC-5.3.2). Texten i en `TEXT_INPUT` lånas ur
`vy_alloc`-arenan bara för det `vy_event` som bär den (SPEC-5.1.6): `Event<'_>` kan inte sparas.

Mockens textmodell är fast (varje tecken `storlek × 0,6` brett, rader `storlek × 1,25` höga); pixlar
kommer bara från `vy-cli render` och konformanssviten. `mock::as_copy_gesture(|| …)` kör en händelse
så som värden levererar Ctrl+C: `clipboard_write` lyckas då utan capability (SPEC-8.2.4).
Mocken räknar inget bränsle, men `MockHost::text_bytes` räknar de byte text sidan lämnat till
`text_measure`, `text_caret` och `dl_text`, som värden debiterar per byte (SPEC-5.3.3): en layout
som mäter samma text om och om igen syns där, och ett test kan sätta ett tak för den.
