# Skriva en Vy-sida med vy-sdk

En guide för den som ska bygga en sida – människa eller agent – och inte har sett Vy förut. Den
förutsätter Rust men inget om Vy. API-referensen är rustdoc för `vy-sdk`: i ett sidprojekt bygger
`cargo doc --no-deps -p vy-sdk` den på ett par sekunder (`target/doc/vy_sdk/index.html`), och i en
checkout lägger `tools/build_docs.sh` den bredvid den här filen. Den normativa texten är `SPEC.md`,
och id:n som `SPEC-10.3.1` pekar dit.

## 1. Tankemodellen

En Vy-sida är en WebAssembly-modul som ritar sig själv. Det finns ingen HTML, ingen CSS, ingen
layoutmotor och ingen DOM: sidan är en `struct` som implementerar `App`, och värden anropar den.

- **`layout()` räknar ut rektanglarna.** Varje sida har en funktion som ur fönstret (och sitt
  tillstånd) räknar fram var allt ligger. Det är den enda layouten som finns (SPEC-2.1.3).
- **`frame` ritar och registrerar trädet.** Värden anropar `App::frame` när den vill ha en bild.
  Sidan ritar allt från början (rektanglar, text, bilder, kurvor) i en *display list* och
  registrerar samtidigt det semantiska trädet – en nod med roll och text för varje synlig text och
  kontroll (SPEC-6.1.2, SPEC-10.1.1).
- **`event` ändrar tillstånd.** Värden levererar inmatning och systemhändelser till `App::event`.
  Sidan ändrar sitt tillstånd och svarar `true` om den vill ritas om (SPEC-5.1.3). Den träfftestar
  mot samma rektanglar som `frame` ritade, eftersom båda frågar `layout()`.

Inget händer mellan händelserna: en stillastående sida kostar ingen CPU (SPEC-6.2.2). En animation
ber om nästa frame med `request_frame()`.

## 2. De sex exporterna

Modulen exporterar exakt sex funktioner och sitt minne (SPEC-4.2.1). Du skriver dem aldrig själv:
`vy_sdk::export!(Page);` sist i `src/lib.rs` genererar dem runt din typ.

| Export | Anropas | `App`-metod |
| --- | --- | --- |
| `vy_init(abi_minor, w, h, scale)` | en gång efter laddning | `init(window, abi_minor) -> Result<Self, VyError>`; ett `Err` stoppar sidan |
| `vy_frame(dt_ms)` | när värden vill ha en bild | `frame(&mut self, f: &mut Frame, dt_ms)` |
| `vy_event(kind, a, b, c, d)` | vid inmatning och systemhändelser | `event(&mut self, event: Event) -> bool` |
| `vy_resize(w, h, scale)` | fönstret ändrade storlek eller DPI | `resize(&mut self, window)` |
| `vy_suspend()` | fliken göms | `suspend(&mut self) -> i32` (valfri; spara tillstånd här) |
| `vy_alloc(size)` | värden ska skriva text till sidan | sköts av SDK:t |

`Frame` finns bara under `frame`; det går inte att rita någon annanstans (SPEC-5.3.2). Texten i
`Event::TextInput` lånas bara under det anrop som bär den (SPEC-5.1.6).

## 3. Komponenterna (`vy_sdk::ui`)

Textfält, knappar och listor behöver du inte skriva själv. `vy_sdk::ui` har färdiga komponenter som
följer samma mönster som sidan: du räknar ut rektangeln i `layout()`, komponenten ritar sig och
registrerar sin nod i `draw`, och hanterar sina händelser i `event` mot samma rektangel.

| Komponent | Roll i trädet | Gör |
| --- | --- | --- |
| `TextBox::new(id)`, `TextBox::multiline(id)` | `text` (fältets namn) + `textbox` | markör, markering med Skift och pekaren, Ctrl+A/C/X, inklistring, IME, radbrytning |
| `Button::new(id)`, `Button::secondary(id)` | `button` | aktiveras av tryck, Enter och mellanslag |
| `Checkbox::new(id, checked)` | `checkbox` | växlar med tryck och mellanslag |
| `RadioGroup::new(first_id, n, selected)` | `radio` × n | ett tryck eller mellanslag väljer |
| `Slider::new(id, min, max, value)` | `slider` | dras med pekaren, pilar, Page Up/Down, Home/End; ritar sitt värde till höger om spåret, inte sitt namn |
| `List::new(row_h)` | `list` + `listitem` × n | virtualiserad, en markerad rad, pilar och Enter |
| `ScrollView::new()` | – | rullar innehåll med hjul, tangenter och list |
| `Column`, `Row`, `split` | – | staplar rektanglar med mellanrum och marginal |

Regler som gäller alla:

- **Ett tema.** `let theme = Theme::new()?;` i `init` registrerar textstilarna. `Theme::custom(palett,
  typsnitt, storlek)` för andra färger; `theme.words = Words::EN` för engelska tillståndsord;
  `theme.radius = 0.0` för fyrkantiga knappar, fält och listor (hörnen är `RADIUS`, 6 px, annars).
- **Samma form överallt.** `komponent.draw(f, rektangel, &theme, …)` i `frame` och
  `komponent.event(&mut ui, rektangel, &theme, …)` i `event`, med samma rektangel.
- **Händelser genom `Input`.** I `App::event`: `let mut ui = Input::new(event);`, ge `&mut ui` till
  varje komponent (inre före yttre – en lista i en rullyta före rullytan), returnera `ui.redraw()`.
  En komponent som använder en pekar-, tangent- eller texthändelse *tar* den, så komponenter efter
  den ser den inte; en fokushändelse tas aldrig. Det ingen tog får sidan med `ui.unhandled()`.
- **Svaret** från `event` är en `Response`: `.activated()` (knapp tryckt, Enter i ett enradsfält,
  rad öppnad), `.changed()` (värdet ändrat), `.redraw()`.
- **Fasta negativa nod-id** för allt som kan få fokus: `TextBox::new(-1)`, `Button::new(-2)`. Fokus
  följer id:t mellan frames (SPEC-10.3.2), och Tab går i den ordning noderna registreras.
- **Ett textfält har alltid ett namn.** En `textbox`-nods text är fältets värde, och platshållaren
  ritas bara, så `TextBox::draw` tar fältets namn som en `Label` och registrerar det som en
  `text`-nod precis före fältet: `Label::shown(rektangel, "Namn")` för en etikett som sidan själv
  ritar i `rektangel` (med `f.text`, utan egen nod), `Label::hidden("Ny uppgift")` för ett namn som
  inte ritas någonstans. Utan namn vet en skärmläsare inte vad ett tomt fält är till för.
- **En lista eller rullyta har ingen fokuserbar roll** (SPEC-10.3.2). Den tar tangenter när den är
  aktiv: efter ett tryck i den som inte gav någon nod fokus, eller när sidan sagt `set_active(true)`.
- **Knappar aktiveras på `POINTER_DOWN`**, som i alla referenssidor.

Sidan `modules/widgets` visar alla komponenter tillsammans.

## 4. Capabilities och manifestet

Allt utöver beräkning och ritning är en *capability* som manifestet begär och användaren eller
policyn beviljar (SPEC-2.1.4, SPEC-8.2.1). Manifestutkastet (`manifest.json`) beskriver sidan:

```json
{
  "abi": "1.0",
  "name": "Att göra",
  "summary": "En lista med uppgifter.",
  "lang": "sv",
  "memory_max": 32,
  "published": "2026-11-06",
  "capabilities": {"ime": {}},
  "fallback": "# Att göra\n\nSidan kräver en Vy-klient."
}
```

| Capability | Ger | Standardpolicy (SPEC-8.2.3) |
| --- | --- | --- |
| `ime` | `ime_begin`/`ime_end`; krävs av varje sida med ett textfält (SPEC-10.4.2) | beviljas |
| `net` `{"origins": ["https://api.example"]}` | `fetch_begin` mot de listade origins (högst 16) | egen origin beviljas, annan efter fråga |
| `storage` `{"quota_kb": 512}` | `state_put`/`state_get`/`state_delete` per origin | upp till 1 MB beviljas |
| `clipboard` | `clipboard_read`, och `clipboard_write` utanför kopieringsgesten | efter fråga |
| `hires_time` | 10 µs upplösning i `now_ms` | nekas |
| `persist_frame` | frames medan fliken är gömd | efter fråga |

- Ett anrop utan beviljad capability ger `Err(VyError::Denied)`; sidan ska fortsätta och visa det,
  aldrig krascha (SPEC-5.3.1). `vy-cli render` beviljar bara det du ger med `--grant`.
- **Kopiering behöver ingen capability:** `clipboard_write` medan sidan hanterar Ctrl+C eller Ctrl+X
  lyckas ändå (SPEC-8.2.4) – `TextBox` gör det åt dig. Ctrl+V kommer som `Event::TextInput`.
- **Bilder** är resurser: `"resources": [{"path": "bild.png", "mime": "image/png", "w": 320, "h": 200}]`.
  `w` och `h` är obligatoriska och måste stämma med filen (SPEC-8.1.2). Resurs `i` i listan är
  `ResourceId(i + 1)` (SPEC-4.5.1). PNG och WebP (`image/webp`) ritas; WebP utan rörelse. En målad
  bild är ofta under hälften så stor i WebP (`docs/notes/webp.md`), och en ikon med få färger är minst i PNG.
- `memory_max` är i wasm-sidor à 64 KB och minst modulens initiala minne plus en (SPEC-8.1.3);
  `vy-cli check-abi` säger modulens.
- **En sida som talar med sin egen server** behöver sajtens origin, och en sida får inte veta var
  den hämtades. Ge den ett block om 128 byte som börjar med `VY-SITE-ORIGIN ` följt av en origin
  att falla tillbaka på (`http://localhost:8080`) och mellanslag, läs det med
  `core::ptr::read_volatile` så att kompilatorn inte viker in det i koden, och skriv samma origin
  i utkastets `net`. `vy-publish build --origin https://din.sajt` skriver sajtens origin över
  blocket och gör den till manifestets enda `net`-origin, som beviljas utan fråga.
  `modules/arena/src/lib.rs` (`ORIGIN`) är ett exempel. I begränsat läge (SPEC-7.4.3) beviljas
  ingenting, inte heller det: sidan ska säga att den inte når sin server.
- **Lagring** är nycklar och värden i byte, per origin. Läs i `init`, skriv när något ändrats:

  ```rust
  // i init: värdet från förra besöket, om det finns och går att läsa
  let mut buf = [0u8; 64];
  let saved = match state_get("val", &mut buf) {
      Ok(n) if n <= buf.len() => Some(&buf[..n]),   // n är värdets hela längd, även över buf
      _ => None,                                     // inget sparat, nekad lagring eller för långt
  };
  // efter en ändring
  let saved_now = state_put("val", &bytes).is_ok(); // Err(Denied) utan `storage`: visa "sparas inte"
  ```

  Värden skriver det sparade till disk inom ett par sekunder, och när fliken göms, laddas om eller
  stängs. Läs alltid tillbaka som indata (avsnitt 9, "Sparad data är indata").

  Alla sidor på en sajt delar samma lagring (SPEC-9.5.1), och `quota_kb` är hur full den får vara när
  **den här** sidan skriver. En sida som sparar lite, en topplista eller en inställning, ska därför
  begära mer än vad sajtens andra sidor sparar tillsammans, till exempel 512, annars får den `Quota`
  så snart någon av dem har sparat mycket. Ge också egna nycklar per sida, som `"hopp.topp"`.

### Sprites: en del av en bild (ABI 1.1)

`Frame::image` ritar en hel bild i en rektangel. `Frame::sprite` ritar en **del** av en bild, så
att en figurs alla rutor kan ligga i ett ark i stället för i en fil var:

```rust
const ARK: ResourceId = ResourceId(1);

// Rutan i kolumn 2, rad 0 i ett ark med rutor om 16 × 16 pixlar, ritad 48 × 48 på sidan,
// spegelvänd så att figuren tittar åt vänster.
f.sprite(Rect::new(x, y, 48.0, 48.0), ARK, Source::cell(2, 0, 16, 16), Mirror::X)?;
```

- **Källan** (`Source`) räknas i bildens egna pixlar från övre vänstra hörnet. En rektangel som
  sticker ut över bilden ger `VyError::Arg` och ritar ingenting.
- **Ingen filtrering.** Varje pixel på sidan får färgen av exakt en pixel i källan. Pixelgrafik
  förblir skarp i varje skala; ett foto som ska förminskas mjukt ska vara förminskat i filen.
- **Spegling** är `Mirror::None`, `X`, `Y` eller `Both`. Det är det enda sättet: en rektangel med
  negativ bredd ritar ingenting.
- **Brickor kant i kant:** låt nästa brickas `x` vara föregåendes `x + w`, med samma `w`
  (`x += w` i en slinga). Då är kanten mellan dem ett och samma tal i klienten, och det blir
  varken glipa eller överlapp, i vilken skala som helst. Räknar du i stället ut varje `x` för
  sig (`x0 + i as f32 * w`) kan två grannar hamna en sextondels pixel isär.
- **Hela bilden** ritas med `Frame::image` och `Fit::Stretch`; `sprite` är för delarna.
- **Ingen toning och ingen rotation.** En figur som ska blinka rött har en röd ruta i arket.
- **Budget:** en sprite kostar 28 byte i listan och rasterbudget för sin yta på skärmen, som en
  bild. I ett fönster om en megapixel eller mer ryms tre lager som täcker hela fönstret i en
  frame, ett fjärde gör det inte; i ett mindre fönster ryms fler (fyra i 1280 × 800, åtta i
  800 × 600).

En sida som anropar `sprite` skriver `"abi": "1.1"` i manifestet. `vy-dev build` och
`vy-publish build` vägrar annars och säger varför, och en klient som bara har ABI 1.0 visar
manifestets `fallback` i stället för sidan. `vy-cli check-abi` skriver ut vilken version en
modul kräver. I ett test säger du hur stort arket är, så prövar SDK:ts värd källrektanglarna som
klienten gör: `mock::with(|h| { h.image_sizes.insert(1, (64, 48)); })`. `modules/sprites` är en
hel sida som exempel.

### 3D-lagret: modeller, en scen och ritningar (ABI 1.1)

`vy_sdk::m3` ritar ett 3D-lager under resten av listan (SPEC bilaga D.4–D.7). En modell laddas
upp en gång med `m3::upload(&model.to_bytes())` och ritas sedan varje frame med `Frame::scene`
först i listan och en `Frame::mesh` per ritning, med en matris som placerar den. Klienten har
djupbuffert, fyra prover per pixel, ljus, solens skuggor och dimma; sidan sorterar ingenting.

- **Uppladdningen kostar 4 bränsle per byte** av modellen i Vys klient, och en hörna är 36 byte. En stor värld
  laddas därför upp **över flera frames**, inte i `vy_init`: där gäller bara gränsen per anrop
  (64 miljoner bränsle), och en värld om 20 MB kostar 80 miljoner. Bygg och ladda upp en bit per
  frame och rita världen när den är klar, som `modules/hopp3d` gör.
- **Varje triangel kostar 8 bränsle** när den ritas, så en frame med 700 000 trianglar har ungefär
  2 ms kvar för resten av sidan. Rita inte det ögat inte ser. Att uppladdning och trianglar
  debiteras står i specen (SPEC-D.4.5); hur mycket är klientens eget mått och kan ändras. En lista har högst 4 096 `mesh`,
  1 000 000 trianglar och 1 000 000 hörn; den som går över får `DlFull` (SPEC-D.4.3).
- **Lagret räknas också mot bildens budget i pixlar** (SPEC-D.4.1; hur klienten räknar står i
  SPEC-9.3.3). Det som inte ryms ritas inte,
  och bilden räknas som för dyr.
- **`m3::RawModel` är en `Model` vars hörn ligger som klienten läser dem** från början. Ta den för mark, murar och annat
  stort som sidan bygger själv, och för att lägga många av samma modell i en (`RawModel::add`): samma byte ut, för en
  bråkdel av bränslet.
- **`m3::upload` tar modellens byte** som SPEC-D.5.1 lägger dem: `Model::to_bytes`, eller byte
  som sidan skriver själv. Att skriva dem direkt sparar en kopia, vilket märks när en värld om
  miljontals hörn byggs inom budget, som i `modules/hopp3d`.
- **Det som rör sig får en ny matris**, inte en ny modell. Ladda upp en modell igen bara när dess
  form ändras, och släpp den gamla med `m3::drop_model`.

ABI 1.1 är fryst och finns i klienten från v0.4.0 (`docs/notes/frysning-1.1.md`). En sida som
använder sprites eller 3D-lagret skriver `"abi": "1.1"` i sitt manifest; en äldre klient visar då
sidans `fallback`, så skriv där vad sidan kräver.

**Ögat och matriserna.** Båda matriserna är 3 × 4, rad för rad, med förflyttningen i fjärde
kolumnen (index 3, 7 och 11). `Mesh::matrix` tar modellen till världen; `Scene::view` tar världen
till ögat, där x är åt höger, y uppåt och z längs blicken. Ett öga i punkten *e* som tittar längs
världens z har alltså `view` = identiteten med −*e* i fjärde kolumnen. `focal` är hur många logiska
pixlar en enhet på avståndet 1 täcker (`höjd / 2 / tan(halva synvinkeln)`), och `centre` är var
blicken träffar fönstret. `Scene` har inget standardvärde, så alla sjutton fälten skrivs ut, och
`scene` ska vara först i listan: före varje `rect` och `text`. `Mesh::new(matrix)` ger en ritning
utan bild som kastar och tar emot skugga; fälten `image` (en bild ur paketet), `tint`, `gloss`,
`unlit`, `casts` och `receives` ändrar det. En modell byggs med `Model::new()`, `.vertex(läge,
normal, uv, färg)`, som ger hörnets nummer, och `.triangle(a, b, c)`.

En hel liten 3D-sida: en kub som snurrar på ett golv, i solens ljus och med dess skugga. Den
behöver inga capabilities, men manifestet ska ange `"abi": "1.1"`. Testet
`sdk_guide_3d_example_builds` i `vy-dev` bygger exakt den här koden till wasm och kör den, så den är
aktuell. Ingen `libm` behövs: vridningen tas ett steg per millisekund i stället för med `sin` och
`cos`.

<!-- exempel: kub/src/lib.rs -->
```rust
//! Kub: en kub som snurrar på ett golv i 3D-lagret (ABI 1.1), i solens
//! ljus och med dess skugga.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use vy_sdk::m3::{self, Mesh, Model, ModelId, Scene};
use vy_sdk::prelude::*;

/// Ett tolftedels varv per sekund: cos och sin för vinkeln en millisekund.
const STEP: (f32, f32) = (0.999_999_86, 0.000_523_6);

/// En låda med mitten i origo och halva sidorna `h`, i färgen `color`.
/// Varje sida har fyra egna hörn, så att den får sin egen normal.
fn cuboid(h: [f32; 3], color: [u8; 3]) -> Model {
    let mut m = Model::new();
    // Varje sida: normalen och två axlar i sidans plan, med u × v = normalen,
    // så att hörnen går moturs sedda utifrån.
    let sides: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ];
    for (n, u, v) in sides {
        let mut k = [0u16; 4];
        let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for (i, (a, b)) in corners.into_iter().enumerate() {
            let p = core::array::from_fn(|j| (n[j] + u[j] * a + v[j] * b) * h[j]);
            let uv = [(a + 1.0) / 2.0, (b + 1.0) / 2.0];
            k[i] = m.vertex(p, n, uv, color).unwrap_or(0);
        }
        m.triangle(k[0], k[1], k[2]);
        m.triangle(k[0], k[2], k[3]);
    }
    m
}

struct Page {
    window: Window,
    cube: ModelId,
    floor: ModelId,
    /// Kubens vridning kring y: cos och sin.
    turn: (f32, f32),
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        // Modellerna laddas upp en gång; varje frame ritar dem med en matris.
        let cube = m3::upload(&cuboid([0.5; 3], [200, 80, 60]).to_bytes())?;
        let floor = m3::upload(&cuboid([3.0, 0.05, 3.0], [120, 130, 120]).to_bytes())?;
        Ok(Self { window, cube, floor, turn: (1.0, 0.0) })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        for _ in 0..dt_ms.clamp(0, 100) {
            let (c, s) = self.turn;
            self.turn = (c * STEP.0 - s * STEP.1, s * STEP.0 + c * STEP.1);
        }
        let (w, h) = (self.window.width, self.window.height);
        f.scene(&Scene {
            // Ögat i (0, 0,8, −3), blicken längs världens z.
            view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.8, 0.0, 0.0, 1.0, 3.0],
            // Omkring 60 graders synvinkel på höjden.
            focal: h * 0.87,
            centre: [w / 2.0, h / 2.0],
            near: 0.05,
            far: 50.0,
            sun_dir: [0.4, 0.8, -0.447],
            sun: [1.0, 0.95, 0.85],
            sky: [0.35, 0.4, 0.5],
            ground: [0.15, 0.13, 0.1],
            fog: [0.7, 0.75, 0.8],
            fog_start: 20.0,
            fog_full: 50.0,
            fog_most: 0.0,
            shadow_centre: [0.0, 0.0, 0.0],
            shadow_radius: 4.0,
            shadow_reach: 10.0,
            clear: [0.7, 0.75, 0.8],
        })?;
        let mut floor = Mesh::IDENTITY;
        floor[7] = -0.55;
        f.mesh(self.floor, &Mesh::new(floor))?;
        let (c, s) = self.turn;
        let cube = [c, 0.0, s, 0.0, 0.0, 1.0, 0.0, 0.0, -s, 0.0, c, 0.0];
        f.mesh(self.cube, &Mesh::new(cube))?;
        // Det som syns har ett namn i trädet.
        f.sem.node(Role::Image, Rect::new(0.0, 0.0, w, h), "En röd kub som snurrar på ett golv")?;
        // Den snurrar: be om nästa frame, annars ritas sidan bara vid händelser.
        request_frame();
        Ok(())
    }

    fn event(&mut self, _event: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::mock;

    #[test]
    fn the_cube_turns_and_keeps_its_size() {
        mock::reset();
        let window = Window { width: 800.0, height: 600.0, scale: 1.0 };
        let mut page = Page::init(window, 1).unwrap();
        assert!(mock::run_frame(&mut page, 0).unwrap() > 0);
        mock::run_frame(&mut page, 1000).unwrap();
        let (c, s) = page.turn;
        assert!(s > 0.0, "it has turned");
        assert!((c * c + s * s - 1.0).abs() < 1e-3, "and not grown");
    }
}
```

Bygg och titta på den som sidan ovan, men med `"abi": "1.1"` i manifestet och fler frames, så att
kuben hinner vrida sig: `vy-cli render target/wasm32-unknown-unknown/release/kub.wasm --out kub.png
--size 800x600 --frames 30`.

### Muslåsning (ABI 1.2)

`pointer_lock(true)` ber Vy att låsa musen åt sidan (SPEC bilaga E). Det kräver ingen capability,
men ett tryck inom en sekund: anropa den när sidan hanterar ett `PointerDown` eller ett
`KeyDown` som inte är en upprepning. Ett släpp räknas inte. `Ok` betyder att begäran är lämnad;
svaret kommer som `Event::PointerLock { locked, why }`. Medan musen är låst kommer musens rörelse
som `Event::PointerDelta { dx, dy, .. }`, summerad till en enda strax före nästa frame, och inga
`PointerMove`. Klick kommer med sidans mitt som plats, och Tab kommer som en tangent. Escape
släpper alltid låset och når aldrig sidan. `why` säger varför låset släpptes eller nekades
(`vy_sdk::event::lock`): `UNAVAILABLE` betyder "inte nu" och sidan kan be igen vid nästa klick,
`UNSUPPORTED` att klienten inte kan låsa musen alls. `pointer_lock(false)` släpper det. En sida som anropar `pointer_lock`
kräver ABI 1.2, så dess manifest ska ange `"abi": "1.2"`. `modules/arena` är ett exempel.

### Ljud (ABI 1.3)

En sida kan låta (SPEC bilaga F). Den gör sina ljud själv: räknar fram dem eller avkodar dem i
modulen, lämnar vart och ett till Vy en gång och spelar det hur ofta som helst. Klienten har ingen
avkodare för något ljudformat.

```rust
use vy_sdk::snd;

// En kanal, 16 bitar, 8 000–48 000 prover i sekunden. Högst 4 MiB per ljud, 256 ljud och
// 16 MiB tillsammans.
let pip: Vec<i16> = (0..2_205).map(|i| if i / 25 % 2 == 0 { 9_000 } else { -9_000 }).collect();
let id = snd::sample(&pip, 22_050)?;
// Styrka till vänster och höger (0–1) och takt (0,25–4, 1 är ljudets egen).
snd::play(id, 1.0, 0.4, 1.0)?;
```

Det kräver ingen capability, men: ingenting spelas innan användaren har tryckt en knapp eller en
tangent i sidan (`VyError::Gesture` tills dess), och sidan hörs bara medan dess flik visas i ett
fönster som har fokus. Högst 64 spelningar per frame (`VyError::Quota`) och 32 som ljuder
samtidigt; en till tystar den äldsta. En spelning har inget handtag och ingen slinga: den tar slut
när ljudet gör det. Sidan får aldrig veta om den hördes. En tystad flik (Ctrl+M eller märket i
adressfältet), en flik utan fokus och en klient utan ljudenhet får samma svar som en som hörs.
`snd_sample` kostar 4 bränsle per byte, så gör långa ljud i en egen frame, ett i taget.
`modules/arena/src/sound.rs` räknar fram ett spels alla ljud och spelar dem där de händer.

**Så låter det i klienten** (SPEC-11.3.6; klientens eget mått, som ingen sida kan läsa av):

- **Styrkan.** Styrkorna läggs ihop, och summan hålls inom det en enda spelning på full styrka ger.
  Går den över ger de starkaste ljuden vika inom 10 ms, och det som är svagare än de hörs som förut:
  musiken går vidare när det smäller. Lämna plats ändå: ljud på full styrka har ingen kvar att vara
  starkare än när något ska höras över dem.
- **Takten.** Ett ljud i 48 000 prover i sekunden som spelas i sin egen takt kopieras rakt av. Allt
  annat läses genom ett filter som kostar klienten omkring fyra gånger så mycket och hörs lika rent.
  Spara därför i 24 000 det som inte har någon diskant att tala om, så blir det hälften så stort.
- **Slutet.** Ett ljud som bryts tonas ut på högst 15 ms. Ett ljud som tar slut av sig självt tonas
  inte: låt det sluta i tystnad.
- **Samtidigt.** Spelningar direkt efter varandra i samma anrop börjar på samma prov. Lager av samma
  musik ligger därför i takt om de startas så, utan `snd::sample` eller `snd::drop` emellan.
- **Mät.** `vy-cli sound <fall> --out <fil>.wav` kör ett konformansfall, blandar det som klienten
  gör och skriver filen, hur starkt det är i LUFS och hur högt toppen når i dBTP.

**Inspelat ljud.** Klienten avkodar inget, så en sida som har inspelat ljud bär det komprimerat och
avkodar det själv. `vy_sdk::qoa` är avkodaren för QOA ("Quite OK Audio", en kanal): omkring 3,2
bitar per prov, och `tools/ljud/qoa.py` skriver sådana filer från WAV.

```rust
use vy_sdk::{qoa, snd};

static PLING: &[u8] = include_bytes!("../res/pling.qoa");

// Ett kort ljud på en gång. Vilka byte som helst går att ge den: den tror inte på vad
// filen säger om sin längd, och ber aldrig om mer minne än byten själva kan rymma.
if let Some((pcm, rate)) = qoa::decode(PLING) {
    let id = snd::sample(&pcm, rate)?;
}
// … och ett långt lite i taget: en frame om 5 120 prover per anrop.
let mut q = qoa::Qoa::open(PLING).ok_or(VyError::Arg)?;
let mut pcm = Vec::new();
while q.frame(&mut pcm) { /* i verkligheten: några anrop per vy_frame */ }
```

Att avkoda kostar omkring 125 bränsle per prov (en frame QOA är 0,64 ms av frame-budgetens 8), och
att lämna ljudet till klienten 4 per byte: en sekund vid 24 000 Hz är 3 ms att avkoda och 0,2 ms
att lämna över. Musik längre än några sekunder delas därför i delar som var och en är ett eget
ljud, med en svans som klingar ut över nästa del: en spelning har ingen slinga, och nästa del
börjar en frame hit eller dit. `modules/arena/src/music.rs` spelar musik så, och
`modules/arena/res/make_music.py` gör delarna.

ABI 1.3 finns i klienten från v0.6.0, och manifestet ska ange `"abi": "1.3"`. Samma version ger
sidan tangenterna med Ctrl medan musen är låst (SPEC-F.3.1): ett spel kan ha duck på Ctrl utan att
Ctrl+W stänger fliken. Och från v0.6.1 stängs en flik vars sida har haft musen låst med Ctrl+W först
vid ett andra tryck inom två sekunder (SPEC-11.3.7), så att ett spel som tappat låset utan att
spelaren märkte det inte stängs under fingrarna. I webbvisningen går ett av sajtens egna spel till
helskärm när det låser musen, där webbläsaren lämnar ut Ctrl+W (Chrome och Edge, SPEC-7.2.15).

### Ljud i rymden och musik (ABI 1.10)

ABI 1.10 finns i klienten från v0.9.0. Den lägger till två saker (SPEC bilaga M).
Klienten spelar QOA-filer direkt ur paketet, i en eller två kanaler, och sidan skickar en **ljudlista**
i varje frame: vem som lyssnar, var allt är, vad som är i vägen och hur rummet klingar. Resten gör
klienten. Den lägger varje ljud på sin plats runt huvudet och låter allt glida, så att inget knäpper.
Sidan räknar aldrig på prover, och musik ligger kvar i paketet i stället för i modulens minne.

`vy_sdk::sound` är vägen dit. Ett `Desk` är sidans mixerbord:

```rust
use vy_sdk::sound::{behind, Bus, Clip, Desk, Listener, Room, Tune, Voice};

const MUSIK: Bus = Bus(1);
const TAL: Bus = Bus(2);

// I init: filerna ur manifestet. Kostar ingen avkodning.
let steg = Clip::open(ResourceId(1))?;
let matta = Clip::open(ResourceId(2))?;
let trummor = Clip::open(ResourceId(3))?;
let mut bord = Desk::new();
bord.set_bus(MUSIK, 0.6);
bord.duck(TAL, MUSIK, 0.3);                       // musiken sjunker undan när någon talar
bord.music.bus = MUSIK;
bord.music.play(Tune::new(vec![matta, trummor], 120.0, 4)); // två lager, 120 slag, 4/4

// När något händer:
bord.shot(Voice::new(steg).at([3.0, 0.0, 5.0]).reach(2.0, 40.0));

// I varje frame:
bord.frame(now_ms());
bord.listener = Listener { at: öra, forward: blick, up: [0.0, 1.0, 0.0] };
bord.hold(1, Voice::new(motor).looped().at(bilen));  // låter så länge den nämns
match bord.send() {
    Err(VyError::Gesture) => {} // ingen har tryckt än: rita ändå
    svar => svar?,
}
```

- **Plats.** Ett ljud med `.at` hörs från platsen och måste ha en kanal. Inom `reach`s första mått är
  det fullt starkt, vid det andra tyst. Utan `.at` hörs det lika överallt: musik, menyer, berättaren.
- **Ett ljud som saknas.** `Clip::open(id).unwrap_or_default()` ger ett tyst klipp, så att sidan fungerar
  utan det.
- **Många ljud i en fil.** `Voice::new(fil).part(från, prover)` spelar en bit av filen. En fil är en rad i
  manifestet och ett av sidans 256 ljud, en bit är ingetdera. Lägg 10 ms tystnad mellan bitarna och börja
  varje på en egen frame i filen (jämna 5 120 prover).
- **Musik under tal.** `duck_over(TAL, MUSIK, 0.36, DuckTimes::SPEECH)` går ned mjukare, väntar mellan två
  meningar och kommer långsamt igen. Säg `bord.soon(TAL)` i varje frame medan repliken hämtas, så är det
  tyst vid första ordet. `bord.gate = 0.0` tystar allt, även ekots svans.
- **Från ett stycke till ett annat.** `music.next` byter på taktstrecket, `music.fade_to(stycke, 1800.0)`
  tonar över på tid och `music.fade_out` till tystnad.
- **Vem som talar.** `vy_sdk::lines::Lines` är kön: en röst åt gången, efter vikt, och en replik som har
  väntat för länge för att vara sann sägs inte. Den ger undertexten och hur mycket av den som syns.
- **Två sorters ljud.** `shot` spelar en gång. `hold(namn, …)` ljuder så länge sidan nämner det i varje
  frame, och flyttar sig dit den säger.
- **Musik.** Lagren i en `Tune` är lika långa och går i takt på provet. `music.layer(1, 0.0, 600.0)`
  tonar ut ett av dem, `music.next(låt)` byter vid nästa taktstreck utan skarv och `music.stop()`
  slutar. En melodi går runt av sig själv; `.around(från, till)` ger den ett förspel och `.once()` ett slut.
- **Väggar.** `behind(fritt, öra, plats, bredvid)` frågar ditt spel hur fri vägen är: `fritt(a, b)`
  svarar 0–1, hur långt en stråle når. Den frågar också på sidorna, så att ljud smyger runt hörn.
  Svaret är vad `.muffle` tar emot.
- **Rum.** `Room::feel(fritt, öra, 2)` känner av rummet med två strålar per frame. `room.echo()` ger
  ekot till `bord.echo` och `room.amount()` hur mycket varje ljud ska ge till det.
- **Fart.** `doppler` ger takten för något som far förbi.
- **Gränser.** 256 röster i listan, 64 hörda på en gång: `.priority` avgör vilka. 8 listor per frame.
  Innan användaren har tryckt på något svarar `send` `VyError::Gesture`. Skicka ändå i varje frame.
- **När allt smäller.** Ryms inte summan ger de starkaste ljuden vika, och musik och tal under dem hörs som förut.
  Du behöver inte sänka allt för säkerhets skull. Det gäller `snd_play` också.
- **Hörlurar.** Ctrl+Skift+M i klienten växlar mellan högtalare, hörlurar och mono. Volymen för fliken ändras med
  hjulet över ljudmärket eller Ctrl+Skift och komma eller punkt. I hörlurar hörs bakom,
  framför, över och under; i två högtalare hörs vänster, höger, avstånd och väggar. Sidan får aldrig
  veta vilket. Säg gärna till användaren, som `modules/ljud` gör.

`python3 tools/ljud/qoa.py encode in.wav ut.qoa` gör filerna, av 16 bitar i en eller två kanaler. Spara
det som har en plats i 48 000 prover i sekunden: örat hör på diskanten om något är bakom eller framför.
I manifestet är de resurser med `"mime": "application/octet-stream"`. En stereominut i 32 000 prover är
1,6 MB.

**Pröva.** `vy-cli sound <fall> --headphones --out fil.wav` skriver det användaren hör. Ett konformansfall
med `sound = "namn"` har allt sidan bad om, lista för lista, som facit i `conformance/sound/namn.txt`.
Ligg runt −23 LUFS med toppar under −1 dBTP. `modules/ljud` är hela exemplet: en gård och ett hus att gå
omkring i. Manifestet ska ha `"abi": "1.10"`.

### Identitet (ABI 1.4)

En sida kan be klienten intyga vem användaren är (SPEC bilaga G). Användaren har sin identitet i
klienten; sidan får aldrig nyckeln eller lösenordet, bara ett intyg som gäller för just den sajten
och just den fråga sidans server ställde.

```rust
use vy_sdk::id;

// `question` är 1–1 024 byte från sidans server: nya slumpade byte varje gång, som servern
// minns och tar emot en gång. Fråga när sidan startar: den som har sagt ja förut får sitt
// intyg utan att trycka på något.
match id::sign(&question) {
    Ok(request) => { /* svaret kommer som Event::IdSigned med det numret */ }
    // Klienten måste fråga användaren, och det gör den bara efter ett tryck i sidan:
    // visa en knapp ("Logga in") och anropa id::sign igen i hanteraren för dess klick.
    Err(VyError::Gesture) => { /* visa knappen */ }
    // Användaren har sagt nej till sajten, eller manifestet begär inte identity.
    Err(VyError::Denied) => { /* sidan utan inloggning */ }
    Err(why) => return Err(why),
}

// Svaret kommer som en händelse, ett för varje begäran som fick ett nummer.
fn event(&mut self, event: Event<'_>) -> bool {
    match event {
        Event::IdSigned { request, assertion: Ok(bytes) } => {
            // Skicka `bytes` till servern nu, eller kopiera dem: de gäller bara här.
            true
        }
        Event::IdSigned { request, assertion: Err(why) } => true, // Denied, Net eller Oom
        _ => false,
    }
}
```

Manifestet begär `"capabilities": {"identity": {}}` och anger `"abi": "1.4"`. Klienten frågar
användaren första gången sidan ber om ett intyg, och minns svaret för sajten. Felen kommer i den
här ordningen:

- `VyError::Denied`: manifestet begär inte `identity`, sidan körs i begränsat läge, eller
  användaren har sagt nej.
- `VyError::Arg`: frågan är tom eller längre än 1 024 byte.
- `VyError::Rate`: en begäran väntar redan på sitt svar, eller sidan har fått 30 nummer på en
  minut. Fråga inte igen medan du väntar: ett dubbelklick ska inte ge två frågor.
- `VyError::Gesture`: klienten skulle behöva fråga användaren, och sidan har inget oanvänt
  tryck från den senaste sekunden. **Ett tryck räcker till en fråga.** Tab räknas inte.

`Event::Capability { cap: Capability::Identity, granted }` säger när användaren ger rätten och när
den tas tillbaka. När den ges utan att sidan väntar på något (användaren ändrade sig i
adressfältet) kan sidan fråga direkt; när den tas tillbaka ska sidan glömma det den visade.

Ett svar `Denied` på en begäran betyder att användaren sade nej, eller att klienten inte fick
fråga just då (en annan fråga väntade, eller fönstret hade inte fokus). `Net` betyder att
användarens ID-tjänst inte gav något certifikat som gäller: försök igen senare. Det är aldrig
användarens nej. Sidan kan inte se om
användaren har ett Vy-ID förrän den får ett ja, och ska inte försöka.

Intyget prövas av sidans server (`vy_id::verify_assertion`), aldrig av sidan. `id::said(bytes)`
läser vad ett intyg säger – namn, kontonummer, tjänst – utan att pröva något: bra för att visa ett
namn medan servern svarar, fel för att avgöra något. Ett intyg säger att användarens klient
svarade på serverns fråga hos den här sajten. Det säger aldrig att användaren har sett eller
godkänt det som står i frågan: använd det för att veta vem som är där, inte som en underskrift.
`modules/intyg` är en hel sida som frågar och visar svaret, och i tester ställs teststödet in med
`mock::with(|h| h.caps.identity = true)`.

ABI 1.4 är fryst och finns i klienten från v0.7.0 (`docs/identitet/README.md`). Manifestet ska ha
`"abi": "1.4"`. En klient före v0.7.0 känner inte capabilityn `identity` och avvisar manifestet
som ogiltigt (SPEC-8.1.2) utan att visa sidans reserv, så en sida som begär den kräver v0.7.0.

### Ljus, glas och linjärt ljus (ABI 1.5)

ABI 1.5 (SPEC bilaga H) lägger tre saker till 3D-lagret, i den här ordningen efter
`Frame::scene` och alla `Frame::mesh`: högst en `Frame::look`, högst 16 `Frame::light` och sedan
`Frame::glass`. Står de i fel ordning ritas inget lager.

- **`m3::Look` ritar lagret i linjärt ljus**: bildernas och hörnens färger läses som sRGB,
  provens ljus får gå över vitt, och bilden får glöd (`bloom`, det som är ljusare än
  `bloom_from`), dis mot solen (`haze`) och en tonkurva före 8 bitar. Färgerna i `Scene`, `tint`
  och ljusen är då linjära: en färg som var `c` i en sida utan `LOOK` blir ungefär `c^2,2`. Ett
  prov håller högst 65 504.
- **`m3::Light` är ett punktljus** med färg 0–64 per kanal och en räckvidd; det lyser upp det som
  står nära och kastar ingen skugga. Lägg de närmaste eller starkaste först om sidan har fler än
  16.
- **`m3::Glass` är en modell som ritas genomskinlig** (`opacity` gånger bildens alfa) eller
  `additive`, som lägger sitt ljus på det bakom, som eld och mynningsflammor. Glas ritas efter
  alla `MESH`, döljer inget bakom sig och skriver inget djup: rita det som är längst bort först.
- **Det kostar.** En `LOOK` kostar två enheter per pixel i bildens budget, och varje ljus gör
  upplysta pixlar dyrare (SPEC-9.3.3). Ett lager med `LOOK` ritas därför bara med grafikkort i ett
  fönster; utan ett fylls ytan med `clear` och klienten säger att sidan behöver ett grafikkort.

ABI 1.5 finns från v0.9.0 (v0.8.0, som frös den, släpptes aldrig). En sida som använder
den skriver `"abi": "1.5"` i sitt manifest; en äldre klient avvisar sidan innan något körs och visar dess
reservtext. Arena använder den. Vad varje del av lagret gör, också det som kom efter 1.5, står i
`docs/3d-lager/MOTORN.md`.

### Matte, platser, former och figurer

En sida behöver ingen egen kod för det som varje 3D-sida gör. Allt ger samma bitar på varje dator, och
inget av det är ett beroende till: en sida som byggs av sajten (`vy-dev build --remote`) har det också.

- **`vy_sdk::math`** har det `core` saknar: `sin`, `cos`, `sin_cos`, `sqrt`, `atan2`, `exp`, `ln` och
  `pow`, och `floor`, `ceil` och `round` som förut.
- **`vy_sdk::space`** är punkter (`V3`) och matriser: `place(läge, vridning)` ställer något på marken,
  `stretch` ger en form av storlek 1 sin storlek, `look(öga, mål)` är `Scene::view`, `ahead` och
  `yaw_of` går mellan en riktning och en vridning, och `turn` är den kortaste vridningen mellan två.
  `chance(a, b, k)` ser ut som slump men följer av talen: gnistor och stenar som ligger likadant i varje
  körning.
- **`vy_sdk::shapes`** bygger former i en `Model`: `cuboid`, `lathe` (allt runt: stolpar, krukor,
  torn), `ball`, `square`, `grid` (mark, segel, väggar) och `ring` (en ring, en skiva eller en
  solfjäder på marken).
- **`vy_sdk::figure`** ritar det en konstnär har gjort. Exportera från Blender eller ett annat program
  som glTF 2.0 och kör `vy-dev import modell.glb res`: det ger `res/modell.vyt`, som sidan tar med
  `include_bytes!`, och bilden `res/modell-0.png`, som manifestet pekar på. `Things` är saker som står
  stilla, på hur många ställen som helst.

```rust
use vy_sdk::figure::Things;
use vy_sdk::space::place;

static TUNNA: &[u8] = include_bytes!("../res/tunna.vyt");

// En tunna på tre ställen, inläst en gång.
let at = [[0.0, 0.0, 6.0], [1.2, 0.0, 6.4], [-3.0, 0.0, 9.0]];
let mut tunnor = Things::new(
    TUNNA,
    ResourceId(1),
    at.iter().map(|&p| (place(p, 0.4), [1.0; 3])).collect(),
)?;
// En del per frame tills allt är uppladdat:
if !tunnor.ready() {
    tunnor.upload_next()?;
}
// och sedan, i varje frame, direkt efter `f.scene`:
tunnor.meshes(f)?;
```

**Långt bort eller många.** Trianglarna är det som kostar: 8 bränsle var, så en modell med 15 000 tar
1,5 % av en frame varje gång den ritas. `vy-dev import modell.glb res --triangles 2000 --name modell-langt`
gör en grövre variant bredvid den hela, med samma bild. Formen, bildens sömmar och öppna kanter håller.

### Figurer som rör sig, och många av dem (ABI 1.9)

ABI 1.9 finns i klienten från v0.9.0.

- **`figure::Figure`** är en figur med skelett. `clip("Spring", t, Some("Hips"))` ger en pose ur ett
  klipp, `go` tar figuren dit, helt eller en bit i taget så att ett språng går över i ett hugg utan ryck,
  och `point` säger var en hand eller ett svärds spets är. `meshes` ritar det figuren håller och `bends`
  figuren själv, böjd av klienten (`BEND`). `bends_by` ger varje del av skinnet sin färg: en figur vars hud,
  hår och kläder är egna delar, målade i grått, ritas i de färger spelaren valt. Funktionen får delen och dess
  plats i `asset().parts`. Gå på delen, till exempel namnet på dess nod (`asset().nodes[part.node as usize].name`):
  `vy-dev import` delar stora nät, så platserna kan bli andra vid nästa import. `worn` säger var en hatt är som
  passades in på huvudet, och `again` ger en till med samma kropp och en egen pose, utan att läsa eller
  ladda upp något igen.
- **`figure::Crowd`** är många av samma figur som delar några poser: skelettet räknas en gång per pose,
  hur många som än har den. `draw_as` ritar en av dem med en annan bild: samma kropp i en annan dräkt.
  `drop_models` släpper dess modeller, för en sida med fler kroppar än den har plats för på en gång.
- **`Things::draw`** ritar saker som står stilla med ett anrop per del i stället för ett per sak
  (`MANY`).
- **`sight::Sight`** är vad scenens öga ser. Klienten ritar det listan har, och varje modell kostar
  framen sina trianglar vare sig den syns eller inte (8 enheter per triangel av framens 8 miljoner), så i
  en värld som står runt om ögat går det mesta till det som är bakom det. `Sight::new(&scene, (w, h))`
  en gång per frame, och `Things::draw_seen` i stället för `draw` ritar bara det som syns eller vars
  skugga syns. För egna listor finns `Part::ball` och `sight::ball` (klotet runt en modell),
  `sight::moved` (samma klot där den står), `sees` och `sees_shadow`. `least` tar bort det som är mindre
  än så många pixlar. I en scen vars vatten speglar (`Frame::mirror`) är det
  `Sight::new(..).mirrored(höjd)`: då räknas också det som bara syns i vattnet. Hör sidan `Event::Budget` har en frame kostat för mycket, och två i rad stoppar
  sidan: ett större `least` i några sekunder är ett bra sätt att svara.
- **`res::File`** läser en av paketets egna filer (`res_read`, SPEC bilaga L.32), så att figurer, banor
  och ljud kan ligga bredvid modulen i stället för i den. Modulen får vara 8 MB och kompileras i sin
  helhet; filerna får vara 32 MB var och 192 MB tillsammans med bilderna, och den som inte läses kostar ingenting.
  Skriv filen i manifestets `resources` som en bild, fast utan mått; allt som inte har en bilds eller
  ett typsnitts filändelse är rådata. `read_next` tar en bit i taget och `keep` ger det en `Figure`
  läser ur.
- **`res::ready`** säger om en fil eller en bild är här (`res_ready`, ABI 1.10, SPEC bilaga M.4). En stor
  sida behöver inte vänta på allt: lägg det som behövs först överst i manifestets `resources`, och skriv
  numret på den första resurs som får komma senare i `later` (`"later": 40`; `icon` och `skeleton` står
  före den). I webbläsaren startar sidan då när de 39 första är här, och resten hämtas medan den körs, i
  listans ordning. Innan en sådan resurs används: `res::all_ready(BANA)?`. Är svaret `false`, rita något
  under tiden, be om en frame till och fråga igen i den; att läsa, rita eller spela det som inte har
  kommit ger `Resource`. En sida med `net` till sin egen sajt får det den frågar efter först. VyberWeb
  och `vy-cli` har alltid allt från början, så prova väntan i webbläsaren, eller i ett test med mockens
  `coming`. En klient som är äldre än fältet säger nej till hela sidan, utan att visa dess `fallback`
  (SPEC-4.3.3): ta med `later` först när de som ska öppna sidan har en klient med ABI 1.10.

`modules/kulle` är ett helt spel gjort så här: figurer, saker, varningar, ljud och regler. `docs/3d-lager/SPEL.md` går igenom hur, från modellen i en fil till en strid
som går att vinna.

### Målade bilder i alla storlekar (ABI 1.9)

`Frame::image` och `Frame::sprite` tar en källpixel för varje pixel på skärmen. Det är rätt för
pixelkonst, men en målad ikon blir taggig när den krymps. `Frame::picture` filtrerar i stället, och
lägger en färg över:

```rust
const IKONER: ResourceId = ResourceId(2);

// Ikonen i kolumn 1, rad 0 av ett ark med 256 pixlar per ruta, i 64 logiska pixlar.
let ruta = Source::cell(1, 0, 256, 256);
f.picture(Rect::new(x, y, 64.0, 64.0), IKONER, ruta, Color(0xFFFF_FFFF))?;
// Samma ikon medan den vilar: mörkare och halvt genomskinlig.
f.picture(Rect::new(x, y, 64.0, 64.0), IKONER, ruta, Color(0x7070_7880))?;
```

- **Färgen** multipliceras med bildens: vitt är bilden som den är, vitt med lägre alfa tonar den, och
  grått gör den mörkare. Bilden behöver bara finnas en gång i paketet.
- **Storlek:** lägg in bilden i den största storlek den ritas i. Krymps den till mindre än en
  fjärdedel hoppar filtret över pixlar, och då är en mindre kopia bättre.
- **Ark:** bara det som ligger i källrektangeln blandas in, så ikoner får ligga kant i kant.
- **Lägen:** bilden hamnar på hela pixlar. En bild som glider långsamt flyttar sig en pixel i taget.
- **Budget:** en bild kostar rasterbudget för sin yta som en `IMAGE`, gånger hur mycket den krymps,
  högst fyra. Den räknas om när dess storlek ändras; en bild som växer varje frame är dyrare för
  klienten än en som står still.

### Handkontroll (ABI 1.9)

Kontrollen kommer som en händelse, `Event::Pad(pad)`, med hela sitt läge: knapparna, båda spakarna
och avtryckarna. Spara den senaste, så vet sidan vad som hålls nere; jämförd med den förra säger den
vad som just trycktes ned. Det finns ingenting att fråga efter: den första händelsen kommer när
användaren trycker på en knapp medan sidan visas. Göms sidan, eller tappar fönstret fokus, kommer en
med allt i vila.

```rust
use vy_sdk::event::{pad, Pad};

// self.pad: Pad är fältet med den senaste.
Event::Pad(now) => {
    if now.pressed(&self.pad, pad::SOUTH) {
        self.jump();
    }
    self.pad = now;
}
// I varje frame: spakarna går från −1 till 1, höger och nedåt är plus, och 0 är vila.
let (right, down) = self.pad.left;
```

Knapparna heter efter sin plats och inte sin bokstav, för den skiljer mellan kontroller:
`pad::SOUTH`, `EAST`, `WEST`, `NORTH`, `LEFT_SHOULDER`, `RIGHT_SHOULDER`, `SELECT`, `START`,
`LEFT_STICK`, `RIGHT_STICK`, `UP`, `DOWN`, `LEFT` och `RIGHT`. Avtryckarna är `pad.triggers`, 0 till
1. Vy läser Xbox-kontroller, och andra som Windows visar som en sådan. Skriv alltid en väg med
tangenter också. Manifestet ska ha `"abi": "1.9"`.

**Knapparna på telefonen.** På en pekskärm ritar webbvisningen en handkontroll över spelet. Skriv i
manifestet vilka knappar ditt spel använder och vad som ska stå på dem, så slipper spelaren gissa:

```json
"touch": {
  "buttons": { "A": "Hoppa", "X": "Slå", "START": "" },
  "no_look": true
}
```

Bara de knappar du nämner ritas. Knapparna är `A`, `B`, `X`, `Y`, `LB`, `RB`, `SELECT`, `START`, `LS`, `RS`,
`UP`, `DOWN`, `LEFT` och `RIGHT`, och texten är högst tio tecken; en tom text ger knappens eget tecken.
De stora knapparna `A`, `B`, `X` och `Y` rymmer omkring sju tecken och de små omkring fem; det som inte får plats klipps.
`"no_stick": true` tar bort spaken och `"no_look": true` att höger tumme vrider blicken. Ett kort tryck bredvid
knapparna är ett klick mitt i sidan, som av en låst mus; med `"taps": true` är det där fingret var, för ett spel som har
något eget att trycka på medan man spelar. Spelet får samma
händelse som av en riktig handkontroll, så ingen kod behövs. Utan `touch` ritas alla fjorton. Fältet kräver
ABI 1.9, och en klient som är äldre än det säger nej till sidan (SPEC-8.1.2).

### Ladda utan att räkna: `store` och `load`

Ett spel med flera platser når två gränser: 8 ms per frame och 64 MiB modeller. `vy_sdk::store` håller reda på båda för
kroppar ur `vy-dev import`:

```rust
use vy_sdk::{load::ALL, store::{Store, Ware}};

const TOWN: u32 = 0;
const CAVE: u32 = 1;
static WARES: [Ware; 3] = [
    Ware::file("hero", HERO_VYT, HERO_PNG, ALL),          // behövs överallt
    Ware::file("house", HOUSE_VYT, HOUSE_PNG, 1 << TOWN),
    Ware::file("rock", ROCK_VYT, ROCK_PNG, 1 << CAVE),
];
// I init: store: Store::new(&WARES)
```

- `store.goes(plats)` säger var man är. `store.frame(använt)` gör så mycket som framen rymmer och svarar vad den nu har tagit
  på sig, `is_there()` om allt är framme och `share()` hur långt det är kvar, 0 till 1.
- `store.body("hero")` ger kroppen när den är läst. `Figure::of`, `Crowd::of` och `Things::of` gör något av den, och det
  gäller så länge sidan lever: medan kroppen är undanlagd ritas inget, och sedan ritas den som förut.
- `store.ahead(plats, använt)` laddar nästa plats medan man spelar, om det finns plats, och släpper aldrig något för den.
- Svara på `Event::Budget` med `store.too_much()`.
- `m3::held()` är hur många byte modeller klienten håller just nu, dina egna också.

Det sidan bygger själv blir arbeten i `vy_sdk::load::Loader`: `Job::file` och `Job::model` med namn, platser och vad de görs
av. Vikterna mäts ur en körning av sidan, byggd med tillvalet `spans`:

```sh
vy-cli conformance --frames ut.jsonl ladda
vy-cli weigh ut.jsonl --out src/weights.rs
```

I varje frame säger sidan först vad den redan har tagit på sig, `loader.begins(ritat)`, och frågar sedan `loader.next(plats, ..)` tills
det är slut. En frame kommer alltid ett steg på vägen, hur mycket sidan än ritar, och aldrig två i rad över budgeten. Ett arbete som ingen har vägt får en egen frame, så en gammal tabell gör laddningen längre men stoppar aldrig sidan. Lägg ett
prov som säger att `loader.unweighed()` och `loader.too_heavy()` är tomma innan du ger ut. Talen bakom står i
`docs/notes/laddaren.md`.

### Det som ligger över spelet: `vy_sdk::hud`

Mätare, tangentrader och mjuka skuggor, så att texten syns mot vilken bild som helst och ingen får rita dem själv.

```rust
use vy_sdk::hud::{self, Caps, Gauge, Side};

// En gång per bild: mätaren faller genast, och det som gick bort står kvar en stund som en blek svans.
self.life.goes(hero.life / 100.0, dt);
self.life.draw(f, Rect::new(62.0, 26.0, 280.0, 10.0), RED, "Liv")?;

// En gång, när sidan börjar: två stilar, bokstaven på tangenten och vad den gör, och om raderna står i mitten.
self.caps = Caps { key: bold, does: plain, centred: true };

// En skugga nedifrån, och tangenterna ovanpå den.
hud::shade(f, Rect::new(0.0, h - 120.0, w, 120.0), Side::Bottom, DARK, self.window.scale)?;
let all = [(String::from("WASD"), "Gå"), (String::from("F"), "Skydd")];
let room = Rect::new(24.0, h - 50.0, w - 48.0, 0.0);
hud::keys(f, room, &self.caps, &all, true)?;
```

`hud::keys` bryter raden själv när fönstret är smalt och säger hur högt det blev; med `false` sist mäter den bara. `hud::band` är en rad text
på ett mörker som tonar ut åt sidorna, och `hud::corners` är fyra hörn runt den man siktar på. Vilken tangent som gör vad säger
`acts::Acts::sign`, så att raderna stämmer när spelaren har bytt tangent eller tagit upp en handkontroll. Mätarna, tangenterna och raden
säger också vad de är för den som inte ser dem (SPEC-10.1.1); hörnen och skuggan säger ingenting, så säg med egna ord vem som är siktad på.
En skugga är en rektangel för varje femte punkt, högst omkring 200. Kullens `menu.rs` använder alltihop.

### Ensam eller flera vid samma bord: `Rules` och `Table`

Reglerna är en egen crate, `no_std`, som bara beror på `vy-rules`. Sidan och servern kör samma kod.

```rust
// rules/src/lib.rs
use vy_rules::{room::Rules, walk::{Ask as Step, Gait, Walker}, wire};

pub struct Game;
#[derive(Clone, Debug, Default)]
pub struct World { pub heroes: [Walker; 4], pub here: [bool; 4], pub count: u32, pub happened: Vec<(u32, What)> }
wire!(struct World { heroes, here, count, happened });
// Ask är vad en spelare ber om i ett steg, Order det man ber om en gång.

impl Rules<4> for Game {
    const VERSION: u8 = 1; // höj den när ett steg eller en struct ändras
    // opens, step, joins, leaves, does, held, both, count, news
}
```

```rust
// room/src/lib.rs, en cdylib: hela regelmodulen
vy_rules::room!(rules::Game, 4);
```

```rust
// Sidan
let table = Table::<Game, 4>::new("mitt-spel");   // man är ensam härifrån
self.table.joins("", b"Bo")?;                     // tills man vill ha sällskap: ett öppet rum, eller en kod
self.table.frame(dt, false, |_| self.asks());     // steg i 60 Hz, och allt som går över nätet
self.table.seat();                                // Alone, Joins, Plays, Waits eller Lost(varför)
```

- Manifestet ska be om `net` till sidans egen sajt. Adressen skrivs in i sidan när den ges ut (`vy_sdk::site::origin`).
- `table.says_who()` i trycket på en knapp låter rummet veta vems konto det är. Servern kontrollerar det, och reglerna får det
  i `Rules::knows`. Det kräver `identity`. Svarar tjänsten inte just då försöker bordet igen av sig självt.
- `table.undone()` är beställningar som var på väg när platsen tappades. Ingen vet om rummet hann göra dem, så de görs inte
  om av sig själva: titta i världen, eller fråga spelaren.
- Det en sida frågar om är vad som helst som ryms i en `Ask`. Se till att inget av det ger ett tal som inte är ändligt eller
  en lista utan slut: då kan ingen i rummet läsa världen. `vy_sdk::room::fits(&värld)` i ett prov säger ifrån, och säger också
  när världen är större än de 64 KiB ett svar får vara.
- Är det en hemlighet vad de andra trycker på sätter spelet `const TELLS_ASKS: bool = false`, tillsammans med sin egen `put_world`.
- Medan en plats läses in: `table.frame(dt, true, …)`. Världen står still och man behåller sin plats i rummet.
- `frame` ger tillbaka världen som den var när rummet har rättat gissningen. Låt det som flyttade sig glida dit med
  `room::Slide`.
- `vy_sdk::walk` är en kropp som går, glider längs väggar, kliver, hoppar och faller på en mark som du beskriver som höjder
  (`Land`). Den ger samma bitar på båda sidor.
- Inget i reglerna får vara maskinens eget: ta `vy_rules::math` för sinus och rot, slump ur världen, och aldrig en klocka.

`vy-dev host` och `vy-serve` ger sidan rum när `<namn>.room.wasm` ligger bredvid `<namn>.vyp`
(`docs/multiplayer/README.md`).

## 5. Determinism

Samma modul, samma indata och samma fönster ger samma display list, byte för byte (SPEC-2.1.5).
Det är vad som gör pixeltesterna möjliga.

- Tid bara via `now_ms()` och `dt_ms`, slump bara via `random()`; headless är båda deterministiska
  (SPEC-5.2.11).
- Inga egna klockor, inga globala räknare utanför sidans tillstånd, ingen iteration över en
  `HashMap` (finns inte i `no_std` ändå; använd `BTreeMap` eller `Vec`).
- Mät text med `text_measure` eller använd storleken `f.text` returnerar; gissa aldrig en bredd.

## 6. Budgeten

`vy_frame` har 8 ms logisk tid, och värdens arbete i importerna (textformning) räknas in
(SPEC-5.3.3). Första överskridandet ger `Event::Budget`, andra i rad stoppar sidan tills vidare.
Rasteriseringen av din display list har samma budget, räknad i pixlar: en helskärmsrektangel per
rad kostar mer än du tror. `vy-dev build` mäter de första framen och varnar i byggloggen, och
`vy-publish build` publicerar inte en sida som bryter budgeten utan `--allow-slow` (SPEC-13.4.1).

- Rita bara det som syns: `List` ritar bara raderna i bild, och en `ScrollView` klipper.
- Mät inte samma text många gånger per frame; räkna ut layouten en gång per frame (eller per
  händelse) och återanvänd den.
- Allokera inte obegränsat per frame: bygg inte strängar för tusentals rader, sätt tak på listor
  och fält (`with_max_len`).

**Hur mycket som är kvar.** Varje bygge slutar med en rad om alla gränser en klient håller sidan till, och varnar
när något har nått 85 %:

```text
room left: resources 147.7 of 192 MB (77 %), manifest 49.5 of 64 KB (78 %), module 5.1 of 8 MB (64 %), branches 117037 of 131072 (90 %), …
warning: branches 117037 of 131072 (90 %); above it a client refuses the page (SPEC-9.3.9): …
```

En sida över en gräns vägras den dagen den kommer dit, och säger inget innan. Ta varningen när den kommer. Minnet,
modellerna och framen är bara det som syntes i de första framen; har sidan fler platser än den första mäts de med
raden nedan.

**Vad varje frame kostar.** `vy-cli conformance --frames ut.jsonl kulle` skriver en rad JSON för varje frame i Kullens fall:
bränsle, värdens del av det, levande modeller med deras byte och minnet. Samma fall ger samma tal till sista enheten, så
två filer går att jämföra rad för rad. Vill du veta *vad* i framen som kostar, märk ut delarna:

```rust
vy_sdk::span!("gräset");
self.grass.draw_seen(f, &sight)?;
vy_sdk::span!("figurerna");
```

En del går från sitt `span!` till nästa, och alla tillsammans är framens bränsle. Märkena finns bara i ett bygge med
SDK:ts tillval `spans` (`vy-sdk = { …, features = ["spans"] }`); utan det är de ingen kod alls, så de får stå kvar.
Mät i det skarpa bygget (`--release`), för ett snabbt bygge är dyrare och ger falska larm.

## 7. Tillgänglighet

- **Trädet är obligatoriskt i praktiken.** En sida utan träd märks *otillgänglig* (SPEC-10.4.1).
  Registrera en nod för varje synlig text och kontroll, varje frame, även det som ligger utanför
  fönstret (SPEC-10.1.1). Rubriker `Role::Heading`, brödtext `Role::Text`, grupper med
  `f.group(Role::Main | Region | Nav, …)`.
- **Etiketter är egna noder.** Ett textfälts nod bär värdet; rita etiketten ovanför med `f.text` och
  registrera den som `Role::Text` före fältet, så hörs den först.
- **Fokus ägs av värden** (SPEC-10.3.1): Tab når aldrig sidan. `Event::Focus { node, gained, .. }`
  säger vart fokus gick; sidan ritar ringen själv (SPEC-10.3.3). Komponenterna gör båda. En sida
  kan inte begära fokus.
- **Tangentbordet räcker.** Allt som går med pekaren ska gå med Tab, Enter, mellanslag och pilar.
  När Tab flyttar fokus till en kontroll utanför bild ska sidan rulla dit
  (`ScrollView::reveal`).
- **Tillstånd står i texten**, eftersom en nod bara har roll och text: "Nyheter (markerad)",
  "Volym: 40". Komponenterna lägger till det.

## 8. En hel sida från början

`vy-dev new att-gora` skriver projektet; byt `src/lib.rs` och `manifest.json` mot det här. Sidan är
en lista med uppgifter: skriv i fältet, Enter eller *Lägg till* lägger till, klicka på en rad och
*Ta bort* tar bort den. Testet `sdk_guide_example_builds` i `vy-dev` bygger exakt den här koden till
wasm och kör en frame, så den är aktuell.

Manifestet är det i avsnitt 4. Hela `src/lib.rs`:

<!-- exempel: src/lib.rs -->
```rust
//! Att göra: en lista med uppgifter. Skriv i fältet, Enter eller
//! "Lägg till" lägger till; klicka på en rad och "Ta bort" tar bort den.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::prelude::*;
use vy_sdk::ui::{self, Button, Column, Input, Label, List, Row, TextBox, Theme};

const BG: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const CARD: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const MAX_TASKS: usize = 100;

// Fasta, negativa nod-id för det som kan få fokus (Tab-ordning = ritordning).
const ID_TASK: i32 = -1;
const ID_ADD: i32 = -2;
const ID_REMOVE: i32 = -3;

/// Alla rektanglar, räknade ur fönstret. frame ritar dem, event träfftestar dem.
struct Layout {
    card: Rect,
    title: Rect,
    field: Rect,
    add: Rect,
    list: Rect,
    remove: Rect,
    count: Rect,
}

struct Page {
    window: Window,
    theme: Theme,
    title: StyleId,
    tasks: Vec<String>,
    field: TextBox,
    add: Button,
    remove: Button,
    list: List,
}

impl Page {
    fn layout(&self) -> Layout {
        let w = (self.window.width - 48.0).clamp(0.0, 560.0);
        let area = Rect::new((self.window.width - w) / 2.0, 24.0, w, 0.0);
        let mut c = Column::new(area, 20.0, 12.0);
        let title = c.next(32.0);
        let mut row = Row::new(c.next(ui::CONTROL_H), 0.0, 8.0);
        let add = Rect::new(0.0, 0.0, 120.0, 0.0);
        let field = row.next((row.rest().w - add.w - 8.0).max(0.0));
        let add = row.next(add.w);
        let list_h = (self.window.height - c.bottom() - 160.0).clamp(120.0, 400.0);
        let list = c.next(list_h);
        let mut row = Row::new(c.next(ui::CONTROL_H), 0.0, 12.0);
        let remove = row.next(160.0);
        let count = row.rest();
        let card = Rect::new(area.x, area.y, area.w, c.height());
        Layout { card, title, field, add, list, remove, count }
    }

    /// Lägg till fältets text som en uppgift; true om något ändrades.
    fn add_task(&mut self) -> bool {
        let text = self.field.text().trim();
        if text.is_empty() || self.tasks.len() >= MAX_TASKS {
            return false;
        }
        self.tasks.push(String::from(text));
        self.field.set_text("");
        true
    }

    fn remove_selected(&mut self, l: &Layout) -> bool {
        let Some(i) = self.list.selected() else {
            return false;
        };
        self.tasks.remove(i);
        let next = i.min(self.tasks.len().saturating_sub(1));
        let next = (!self.tasks.is_empty()).then_some(next);
        self.list.select(next, l.list, self.tasks.len());
        true
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let theme = Theme::new()?;
        Ok(Self {
            window,
            title: text_style(Font::Sans, 26.0, 700, theme.palette.ink)?,
            theme,
            tasks: Vec::new(),
            field: TextBox::new(ID_TASK).with_max_len(200),
            add: Button::new(ID_ADD),
            remove: Button::secondary(ID_REMOVE),
            list: List::new(40.0),
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let l = self.layout();
        let t = self.theme;
        f.rect(Rect::new(0.0, 0.0, self.window.width, self.window.height), 0.0, BG)?;
        f.rect(l.card, 12.0, CARD)?;
        f.group(Role::Main, l.card, "", |f| {
            f.text(l.title.x, l.title.y, l.title.w, self.title, "Att göra")?;
            f.sem.node(Role::Heading, l.title, "Att göra")?;
            // The field's name in the tree; nothing is drawn for it.
            let label = Label::hidden("Ny uppgift");
            self.field.draw(f, l.field, &t, label, "Ny uppgift")?;
            self.add.draw(f, l.add, &t, "Lägg till")?;
            self.list.draw(f, l.list, &t, &self.tasks[..])?;
            self.remove.draw(f, l.remove, &t, "Ta bort")?;
            let count = format!("{} av högst {MAX_TASKS} uppgifter", self.tasks.len());
            let y = l.count.y + (l.count.h - t.line_h) / 2.0;
            f.text(l.count.x, y, 0.0, t.text, &count)?;
            f.sem.node(Role::Text, l.count, &count)?;
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let l = self.layout();
        let t = self.theme;
        let mut ui = Input::new(event);
        let enter = self.field.event(&mut ui, l.field, &t).activated();
        let add = self.add.event(&mut ui, l.add, &t).activated();
        let remove = self.remove.event(&mut ui, l.remove, &t).activated();
        self.list.event(&mut ui, l.list, &t, &self.tasks[..]);
        let mut changed = false;
        if enter || add {
            changed |= self.add_task();
        }
        if remove {
            changed |= self.remove_selected(&l);
        }
        ui.redraw() || changed
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::event::key;
    use vy_sdk::mock;

    #[test]
    fn add_and_remove() {
        mock::reset();
        let window = Window { width: 800.0, height: 600.0, scale: 1.0 };
        let mut page = Page::init(window, 0).unwrap();
        let focus = Event::Focus { node: NodeId(ID_TASK), gained: true, keyboard: true };
        assert!(page.event(focus));
        assert!(page.event(Event::TextInput { text: "Handla" }));
        let enter = Event::KeyDown { code: key::ENTER, modifiers: Modifiers(0), repeat: false };
        assert!(page.event(enter));
        assert_eq!(page.tasks, ["Handla"]);
        assert_eq!(page.field.text(), "");
        assert!(mock::run_frame(&mut page, 0).unwrap() > 0);
        mock::with(|h| assert!(h.sem.iter().any(|n| n.text == "Handla")));
        let row = page.list.row_rect(page.layout().list, 0);
        let press = Event::PointerDown { x: row.x + 5.0, y: row.y + 5.0, button: 1, modifiers: Modifiers(0) };
        assert!(page.event(press));
        let remove = page.layout().remove;
        let press = Event::PointerDown { x: remove.x + 5.0, y: remove.y + 5.0, button: 1, modifiers: Modifiers(0) };
        assert!(page.event(press));
        assert!(page.tasks.is_empty());
    }
}
```

Bygg, kontrollera, titta och testa:

```sh
cargo build --release --target wasm32-unknown-unknown
vy-cli check-abi target/wasm32-unknown-unknown/release/att_gora.wasm
vy-cli render target/wasm32-unknown-unknown/release/att_gora.wasm --out preview.png --size 800x600 --grant ime --dump-semantic semantic.json
cargo test
vy-dev build
```

## 9. Vanliga misstag

| Misstag | Följd | Rätt |
| --- | --- | --- |
| Textfält utan `"ime": {}` i manifestet | konformanssviten avvisar sidan (SPEC-10.4.2); `ime_begin` nekas | begär `ime` så fort sidan har en `textbox` |
| Bild utan `w`/`h` i manifestet, eller fel storlek | manifestet valideras inte; värden avvisar bilden med `E_RESOURCE` (SPEC-8.1.2, SPEC-6.5.1) | ange bildens verkliga storlek i pixlar |
| Glömd semantisk nod | texten finns inte för skärmläsare, sök eller markering; Tab hoppar över kontrollen | `f.sem.node(…)` för varje text, komponenterna för kontroller |
| Textfält utan namn (bara en platshållare) | en skärmläsare möter ett tomt fält utan att veta vad det är | `Label::shown(…)` eller `Label::hidden(…)` i `TextBox::draw`; platshållaren når aldrig trädet |
| Ny nod före en fokuserad kontroll med automatiskt id | id:n flyttas, fokus hamnar på fel nod | fasta negativa id för allt fokuserbart |
| Obegränsad allokering per frame (en `format!` per rad i en lång lista, växande `Vec`) | minnet tar slut mot `memory_max`, budgeten spricker | tak på data, återanvänd buffertar, rita bara det som syns |
| `event` returnerar `false` efter en ändring | ingen ny frame; skärmen visar det gamla | `ui.redraw() \|\| ändrat` |
| `request_frame()` i varje frame utan animation | sidan bränner CPU i onödan (SPEC-6.2.2) | be om frames bara medan något rör sig |
| Panik (`unwrap`, indexering utanför) | fliken stoppas | returnera `Err`, hantera `Err` |
| Layout räknad på två ställen | träffytor och ritning glider isär | en `layout()` som både `frame` och `event` använder |
| Glömd `resize` | sidan ritar för det gamla fönstret | spara `window` i `resize` (och klampa rullningen) |
| `std`, trådar, WASI | modulen avvisas (SPEC-4.2.2, SPEC-4.2.3) | `#![cfg_attr(not(test), no_std)]` och `alloc` |

**Sparad data är indata.** En sida får aldrig kunna stoppa sig själv med data den har sparat. Det
`state_get` ger tillbaka är vad en tidigare version av sidan, eller ett fel i den, lade dit, och det
läses i `init` vid varje besök: en sida som inte tål värdet går inte att öppna igen förrän någon
rensar lagringen. Läs därför tillbaka som du läser indata utifrån. Kontrollera varje längd och
varje antal mot värdets slut; avvisa ett värde som har mer än sidan själv tar emot (fler kort, fler
punkter, mer bläck, en cell två gånger) i stället för att visa det; och gör det som kostar
(tolkning, radbrytning, omräkning) i steg över flera frames när värdet är stort, inte i `init` och
inte i en enda frame. Mät sedan värsta fallet och inte exemplet: ge sidan det största och det
besvärligaste värde kvoten rymmer i ett fall i `conformance/cases.toml` (`state = [{key = "…",
hex = "…"}]`) och läs den dyraste framen med `vy-cli conformance --stats` (bränsle och
rasterisering mot budgeten, SPEC-5.3.3 och SPEC-12.2.4). Exempelsidornas prov av det
slaget, 300 slumpade värden, avklippta värden och hela kvoten för var och en, står i
`crates/vy-cli/src/budget_tests.rs`.

## 10. Testa nativt

SDK:t har en mock av värden (`vy_sdk::mock`), så `cargo test` kör sidans logik utan wasm-motor:
`mock::reset()`, `mock::run_frame(&mut sida, 0)` för en frame, `mock::with(|h| h.sem …)` för
trädet och `h.frame_ops()` för display listen, `h.caps.ime = true` för att bevilja capabilities och
`mock::as_copy_gesture(|| …)` för en händelse under kopieringsgesten. Mockens text är fast: varje
tecken är 0,6 × storleken brett och en rad 1,25 × storleken hög. Pixlar kommer bara från
`vy-cli render`.

Med `h.caps.net = true` håller mocken sidans anrop öppna i `h.fetches` (id, metod, adress och
kropp) utan att göra något anrop. Testet svarar själv: `h.answer_fetch(id, bytes)` ger svaret som
`fetch_read` sedan lämnar ut, och `sida.event(Event::FetchDone { request: id, status: 200, bytes })`
säger till sidan att det har kommit. Så provas en sida mot en låtsasserver som är sen eller tappar
svar (`modules/arena/src/tests.rs`).

`h.crowds(fönster, minst)` är en lista över det som är i vägen i den senaste framen: texter som ligger på
varandra, sticker ut ur fönstret eller går över kanten på en knapp, och det som är mindre att trycka på än
`minst`. Den ska vara tom i varje fönster sidan är till för, och för varje meny:

```rust
for (width, height) in [(1280.0, 800.0), (844.0, 390.0), (390.0, 844.0)] {
    let window = Window { width, height, scale: 1.0 };
    sida.resize(window);
    mock::run_frame(&mut sida, 16).unwrap();
    let bad = mock::with(|h| h.crowds(window, 24.0));
    assert!(bad.is_empty(), "{width} x {height}: {bad:#?}");
}
```

Mocken äger inget fokus. Flytta det som värden gör vid Tab: först
`Event::Focus { node: gamla, gained: false, .. }`, sedan `gained: true` för den nya noden. Annars
tar den förra kontrollen fortfarande tangenterna. Tangentkoder är `i32` (`vy_sdk::event::key`).

### Många bilder ur ett bygge

`vy-cli shots sida.vyp lista.txt --out bilder` spelar sidan en gång för varje rad i listan, tar bilderna och
skriver vad den dyraste framen kostade: `meny 844x390@2 until:Spela tap:Spela wait40 shot`. Orden står i
`docs/3d-lager/SPEL.md`, "Bilderna och texterna".

### Händelser utan fönster

`vy-cli conformance` kör sidan som klienten gör, utan fönster: den spelar upp händelser, låter
värden äga fokus (Tab går genom trädets fokuserbara noder), kan starta om sidan med den gamla
lagringen och jämför slutbilden och det semantiska trädet med sparade facit. Den vill ha en rot
med den här formen, som du lägger bredvid projektet:

```
prov/
  conformance/cases.toml             fallen
  conformance/manifests/min_sida.json   sidans manifest.json, under modulens namn
  target/wasm/min_sida.wasm          modulen, kopierad ur target/wasm32-unknown-unknown/release/
```

Ett fall som skriver i ett fält, trycker på en knapp, startar om sidan och ser att värdet finns
kvar:

```toml
[[case]]
name = "min-sida-sparar"
module = "min_sida"
width = 800
height = 600
semantic = "min-sida-sparar"
capabilities = ["ime", "storage"]
events = [
  {kind = "key_down", code = 43},                  # Tab: värdens fokus till första kontrollen
  {kind = "text_input", text = "450"},
  {kind = "key_down", code = 43},
  {kind = "key_down", code = 40},                  # Enter på knappen
  {kind = "pointer_down", x = 300, y = 250},
  {kind = "pointer_move", x = 390, y = 250, buttons = 1},   # buttons = 1: knappen hålls nere (krävs för att dra)
  {kind = "pointer_up", x = 390, y = 250},
  {kind = "suspend"},
  {kind = "reinit"},                               # ny instans med den gamla lagringen
]
```

`vy-cli conformance --root prov --update` skriver `prov/conformance/golden/<name>.png` och
`prov/conformance/semantic/<semantic>.json`: titta på bilden och läs trädet. Samma kommando utan
`--update` jämför mot dem och fäller ett fall som ändrats eller som har en frame över budgeten;
`--stats` visar vad varje frame kostade. Fallen kör modulen och manifestutkastet, inte det
signerade paketet från servern, och roten är en kopia: kopiera modulen på nytt efter varje bygge.
Tangentkoderna är USB HID (43 Tab, 40 Enter, 44 mellanslag, 79–82
pilarna). Alla händelser och fält står i huvudet på `conformance/cases.toml` i repot.
