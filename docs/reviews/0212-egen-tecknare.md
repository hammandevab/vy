# PR #170 – Klientens fönster kan ritas av ett program som har ett eget sätt

Granskad commit: **f1ebd400**, mot b1e27269.

**Vad ändrades.** Ett program byggt med klientens crates kan lämna en `Painter` till `window::run_with` och rita
fönstret själv. `vy_render::render_over` ritar listans 2D-del över ingenting, att lägga ovanpå ett eget 3D-lager.

**Spec-id som berörs.** SPEC-12.3.1 (bryts, fynd 1), SPEC-D.4.1, SPEC-5.3.3, SPEC-11.3.2, SPEC-11.3.4. Inga ändras.

**Risk.** Klienten själv ritar som förut. Fel här drabbar den som bygger en egen tecknare, och dess användare.

## Fynd

1. **Stoppar. `vy-shell` är för stor.** Med `SPEC.md` och `CLAUDE.md` är den 401 209 tokens; SPEC-12.3.1 ger
   400 000. Före PR:en var den 399 628. *Visat:* egen räkning, och CI-jobbet `size` är rött på
   `spec_12_3_1_codebase_tokens` med samma tal. *Rättning:* flytta ut minst 4 840 byte, och det som rättningarna
   nedan lägger till. `vy-render` har 1 183 tokens kvar.

2. **Allvarligt. `render_over` glömmer vad 3D-lagret kostar** (`vy-render/src/raster.rs:2316`). 2D-delen får hela
   budgeten för sig, fast SPEC-D.4.1 räknar lagret först och inte ritar något efter en `MESH` som inte ryms.
   Rapporten som ska till `page_drawn` säger att allt gick bra, så sidan får aldrig `KIND_BUDGET`. *Visat:* 1024 × 768,
   50 `MESH` och 4 `RECT`: `render` kapar vid opkod 43 av 55, `render_over` ritar alla 55 med `truncated: false`.
   Med 20 `MESH` likadant, 24 av 25. Notens "vad listan får kosta sägs av skalet som förut" stämmer alltså inte.
   *Rättning:* ta emot lagrets `Charge` (enheter och `cut`), och jämför rapporten med `render` i provet.

3. **Allvarligt. Panik i `resize` stänger klienten** (`vy-shell/src/window.rs:155`). Bara öppningen och `present` går
   genom `guarded`; `resize`, `describe` (rad 148) och tecknarens `Drop` (rad 437) gör det inte. `Painter` och noten
   lovar processorvägen vid panik. *Visat* i ett fönster under Xvfb: panik i `resize`, och panik i `Drop` efter panik i
   `present`, gav båda slutkod 101 och inget fönster. `describe` är läst. *Rättning:* led alla tre genom `guarded`.

4. **Bör rättas. Inget säger att programmet måste svara på `--tab`** (`window.rs:1137`). Flikarna startas som
   programmets egen fil med `--tab`. *Visat:* ett program som bara anropar `run_with` med en sida startade sig självt
   44 gånger på 8 sekunder, ett fönster var. `sandbox::lockdown` måste det också anropa själv; annars saknas
   sandlådan, och då säger klientens rad det (läst). `run` har samma krav, men hade bara klienten som användare.
   *Rättning:* skriv det vid `run_with` och i noten, eller lägg `--tab`-delen av `main.rs` i en funktion att anropa.

5. **Bör rättas. Loggen säger fel orsak.** En tecknare som slutar gå loggas som "GL failed (tappad)" (rad 436 och 463).
   En som inte går att öppna nämns bara på stderr (rad 519), som en Windows-utgåva inte har, och inte i flikarnas logg
   som GL-vägens orsak. `guarded` (rad 163) kastar panikens text, som `gl::guarded` behåller. *Visat* på stderr under Xvfb;
   flikarnas logg är läst.

6. **Litet. Ett minimerat fönster ger en bild i annan storlek än den sagda.** `resize` hoppar över 0, men skalet gör
   sin bild 1 × 1 (2 × 2 i skala 1,5) och vill ritas. Den som litar på storleken från `resize` läser utanför bilden.
   *Visat* i ett skal utan fönster; om Windows ber om en bild då är inte prövat. *Rättning:* säg det vid `present`.

7. **Litet. En egen tecknare kan inte säga att den lämnade lagret oritat.** `page_drawn` läser det ur flikens egen
   `Renderer`, så klientens rad om grafikkort och gränsen på 500 ms (SPEC-11.3.4) gäller den inte. *Läst.*

8. **Litet. "Samma bild över vitt" är nästan sant.** 300 slumpade listor: högst 3 nivåer fel. Men 64 lager med alfa 8
   ger 14, och 200 med alfa 4 ger 50, över hela ytan. `RgbaImage` säger dessutom rak alfa, och här är den
   förmultiplicerad. Hänvisningen till SPEC-11.3.4 vid `Painter` (rad 116) ska vara SPEC-11.3.2.

## Prövat utan fynd

- `run` och en egen tecknare byggd på `render_over` ger samma skärmbild av `hello`, pixel för pixel, efter en ändrad
  storlek. Det gör också fyra tecknare som ger fel eller panik i öppningen eller i `present`.
- Efter en misslyckad öppning finns ett enda fönster kvar. Tecknaren får det dolt; tillgänglighetsadaptern görs
  efteråt, för det fönster som blir kvar (läst).
- `AssertUnwindSafe` är samma avvägning som GL-vägen gör. Skalet ritade vidare efter paniken.
- Text, klipp, vägar, bilder, sprites och `PICTURE` i `render_over`: rätt förmultiplicerade, och samma rapport som
  `render` när listan inte har något 3D-lager.

**Bevis.** Gröna: `over_tests` (2), `window::` 7 av 8 (den åttonde saknar byggda moduler här), clippy för `vy-shell`
utan `gl`, rustfmt för två av filerna, `spec_trace.py` (469 av 469). Inget prov i PR:en öppnar ett fönster med
`run_with`; de prövar `guarded` och `resize` var för sig. Inga guldbilder ändrades.

**Inte prövat.** Windows, macOS, Wayland, ett riktigt grafikkort (här lämnar klienten GL för processorn), en tappad
GL-kontext, och om processorvägen kan ta över ett fönster där tecknaren haft Vulkan eller Direct3D. Konformanssviten.

**Nya beroenden.** Inga. winit blir en del av `vy-shell`s publika yta.

**Hotbild.** Oförändrad för en sida, utom att fynd 2 låter den rita mer än budgeten. Tecknaren får hela `&mut Shell`,
som GL-vägen: att den "inte bestämmer något" är en överenskommelse och inget som koden hindrar.

**Rekommendation.** Merge efter 1, 2 och 3. Fynd 4 och 5 bör rättas i samma PR.

## Efter granskningen

Skrivet av den som skrev koden. Alla åtta fynden är rättade.

- **1:** bildtidsmätaren (`pace.rs`) är en egen låda, `crates/vy-pace`, och tidtagningen av 3D-lagret på grafikkortet
  (`layer_time.rs`) ligger bredvid den. Båda nås på samma vägar som förut. Räknat för hand har vy-shell omkring 2 000
  token kvar och vy-render omkring 1 300; CI-jobbet `size` säger det på riktigt.
- **2:** `render_over` räknar lagret först, och `layer_charge` säger vad det kostar och var listan tar slut, så att den som
  ritar lagret vet när den ska sluta. Provet `the_layer_is_charged_first` jämför rapporten med `render` för fem listor
  över gränsen: `MESH` som inte ryms, och ett lager som ryms men lämnar för lite åt det platta.
- **3:** öppningen, `describe`, `resize`, `present` och `Drop` går alla genom `guarded`. Prövat med granskarens eget
  program i ett fönster under Xvfb: panik i var och en av `resize`, `present`, `Drop` och öppningen, och en öppning
  som svarar fel. Fem av fem stod kvar med processorvägen.
- **4:** `vy_shell::tab::process` gör hela flikens del, sandlådan först, och `run_with` och noten säger att den måste
  anropas. Klienten själv använder den.
- **5:** raden säger "the painter given failed (its resize panicked: ...)" eller "GL failed (...)", en misslyckad öppning
  står först i den rad som flikarnas logg och devtools visar, och panikens egna ord följer med.
- **6, 7, 8:** sagt i dokumentationen: bildens egen storlek gäller, ett lager som inte kan ritas lämnas till
  `PageLayer::raster`, bildpunkterna är förmultiplicerade, "så när som på avrundningen", och SPEC-11.3.2.
