# PR #172 – SDK:t ligger i projektet

Granskad commit: **0db2e006** (koden i a83306ba), mot 35d7b904.

**Vad ändrades.** `vy-dev new` lägger SDK:t i det nya projektet, i mappen `vy/`, i stället för att låta cargo hämta hela
Vy:s repo. Det nya kommandot `vy-dev upgrade` byter mappen, och `vy-dev build` lägger dit den om den saknas.

**Spec-id som berörs.** SPEC-9.7.1 (provet av en release läser den nya raden). Ingen mening ändras.

**Risk.** Ett nytt projekt fungerar, också utan nät. Risken ligger i `vy-dev upgrade`, som skriver i filer användaren har
ändrat, och i att ett projekt säger fel om vilket SDK det har.

## Fynd

1. **Allvarligt. `vy-dev upgrade` skriver om `Cargo.toml` rad för rad och kan förstöra den** (`kit.rs`, `upgrade`). *Visat*
   i fyra projekt:
   - `exclude = ["vy", "tools"]` får en andra `exclude` ovanför sig, och cargo läser inte filen längre ("duplicate key").
   - `features = ["shots"]` och en kommentar efter `vy-sdk` försvinner utan ett ord. `docs/SDK.md` ber själv om `features`.
   - Står beroendet som `[dependencies.vy-sdk]` ligger git-adressen kvar, men kommandot säger att SDK:t är i `vy/`. *Läst:*
     samma sak för `vy-abi`, och för andra mappar än `rules/` och `room/`.
   - En fil med Windows radslut skrivs om i sin helhet.

   Samma stränga jämförelse gör att `vy-dev build` inte lägger dit en saknad mapp när raden har `features` (visat).
   *Rättning:* räkna ut allt innan något skrivs. Byt bara `git`, `rev`, `tag` och `path`. Känns formen inte igen: ändra
   inget och skriv vad användaren ska göra. Ett prov för varje fall.

2. **Allvarligt. `upgrade` tar bort det användaren har lagt i `vy/`** (`kit::write`). En egen anteckning och en egen rättning i
   `button.rs` försvann, och kommandot sa bara "wrote vy". *Visat.* Det räcker att `vy/vy-sdk/Cargo.toml` finns för att
   mappen ska räknas som vår. `build` säger inte heller till om en fil i `vy/` är ändrad. *Rättning:* spara en
   kontrollsumma i mappen, och stanna med filernas namn om något skiljer, eller flytta den gamla mappen åt sidan.

3. **Bör rättas. Ett avbrott mitt i lämnar ett trasigt projekt.** Den gamla mappen tas bort först. Saknas `vy-sdk` säger både
   `build` och `upgrade` att mappen "is not Vy's kit". Saknas bara några filer tror `build` att allt finns, och
   cargo klagar på moduler. *Visat* med halva mappar. *Rättning:* skriv till en mapp bredvid och byt namn sist.

4. **Bör rättas. Inget prövar att `vy/` är från den commit som står i `LAS-MIG.md`.**
   - Utan `VY_BUILD_COMMIT` frågas git när `new` körs, inte när verktyget byggs. Efter `git pull` får det gamla SDK:t den
     nya commitens namn. *Visat* genom att peka git på ett annat repo. Släppta byggen har värdet och berörs inte.
   - `tools/mall.sh <commit>` tar SDK:t ur arbetskopian och skriver den commit man angav, och `tests/mall.rs` hoppar nu
     över `vy/`. *Läst.* I dag stämmer mallarna: båda är lika med det som `new` skriver här.
   - När `build` lägger dit en saknad mapp ändras inte `ARG VY`, fast texterna säger att de är samma commit. *Visat.*

   *Rättning:* läs commiten i `build.rs`, låt `mall.sh` vägra om SDK:t skiljer sig från commiten, och skriv `ARG VY` i
   loggen när den inte stämmer.

5. **Bör rättas. Handböckerna skickar läsaren till ett `rev` som inte finns.** `handbook_newest.md` rad 12–15 och
   `handbook_preface.md` rad 66 och 104 säger att commiten står i `Cargo.toml`. Den står i `vy/LAS-MIG.md`. Det är de
   filerna en assistent får. Gamla är också `RELEASING.md` rad 109, inledningen i `release.yml` och `windows-prov.yml`,
   och kommentarerna vid deras steg. Noten säger "utan sina prov", men 129 prov som ligger inne i källfilerna följer med.

6. **Bör rättas. Kontrollerna på GitHub bevisar lite mindre.** `mall.yml` startar inte när `kit.rs`, `crates/vy-dev/build.rs` eller
   SDK:t ändras. `smoke` hämtar inget från GitHub längre, fast kommentaren säger att den faller om commiten saknas där.
   Inget prov bygger utan nät, som är hela löftet. *Läst.* *Rättning:* lägg till filerna, kräv rätt `ARG VY` i `smoke` och
   `windows-prov`, och sätt `CARGO_NET_OFFLINE=true` på bygget där.

7. **Litet.**
   - Cargo visar varningar i SDK:t nu när det är en mapp; ur git var de tysta (visat). En nyare Rust kan alltså ge
     användaren varningar om kod som inte är hens.
   - `build.rs` ser inte `pub(super) mod a;`, `mod a; // text` eller en indragen `mod a;`. Ingen sådan rad finns i dag, och
     provet som bygger ett projekt faller om modulen behövs där. *Rättning:* stanna på en rad med `mod` som inte känns igen.
   - `wasm_is_there` kontrollerar inte igen efter `rustup`. Pekar `RUSTC` på en annan Rust går bygget vidare
     (visat), och det gamla, svåra felet bör komma tillbaka (läst).
   - `vy-dev serve` bygger inte om efter `upgrade`, om bara `vy/` ändrades. *Läst.*
   - Licensen (MIT) ber om att texten följer med kopior. Den ligger inte i `vy/`.

## Prövat utan fynd

- Ett nytt spel byggs och signeras med cargo utan nät, från tom byggmapp: 16 sekunder här. `cargo fmt --all` rör inget.
- Är `vy/` en symbolisk länk byts bara länken; det den pekar på är orört. En mapp `vy/` utan SDK lämnas i fred.
- Att köra `rustup target add` utan att fråga är rimligt: kommandot skrivs ut först, det lägger bara till, och det står i
  `DEVELOPING.md`. Utan nät kommer rustups fel och vad man ska göra. Prövat med låtsasprogram i stället för rustup.
- `build --remote` och `publish --remote` skickar bara `src/`, `res/` och manifestet, och `serve` bevakar inte `vy/`.
  Studios agent når mappen, som är tänkt, men kan också ändra i den (fynd 2). *Läst.*
- `build.rs` skriver filerna i fast ordning och inga sökvägar från datorn.
- Inget privat spel eller privat repo nämns.

**Bevis.** Gröna här: proven i `kit`, `mall` och `spec_trace.py` (469 av 469). På GitHub var inget jobb klart.

**Inte prövat.** Windows, macOS, Docker-bilden, Railway, två byggen mot varandra, en riktig hämtning med rustup, hela
sviten, och siffran 975 MB.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

**Rekommendation.** Merge efter fynd 1, 2 och 3. Fynd 4, 5 och 6 är små och bör med i samma PR. Fynd 7 kan vänta.

## Uppföljning (byggaren)

- **Fynd 1:** `upgrade` räknar ut allt innan något skrivs, i projektets alla `Cargo.toml`. Bara `git`, `rev`, `tag`,
  `branch`, `version` och `path` byts; `features`, kommentarer, andra `exclude` och Windows radslut står kvar. En form den
  inte känner igen stoppar den med filens namn och hur raden ska skrivas. `build` känner igen raden även med `features`.
- **Fynd 2:** `vy/filer.txt` har en kontrollsumma för varje fil. Är något ändrat eller tillagt stannar `upgrade` och räknar
  upp filerna; `--over` skriver över.
- **Fynd 3:** mappen skrivs bredvid och byter namn sist.
- **Fynd 4:** `build.rs` läser commiten när verktyget byggs. `mall.sh` vägrar när SDK:t eller `vy-dev` skiljer sig från
  commiten, `tests/mall.rs` jämför mallarnas mapp med dess egen lista, och `build` säger när `ARG VY` är en annan commit.
- **Fynd 5:** handböckerna, `RELEASING.md` och de två arbetsflödena säger det som gäller nu.
- **Fynd 6:** `mall.yml` startar för `kit.rs` och `build.rs` (en ändring i SDK:t når mallarna först när `mall.sh` körs, och
  då ändras `mall/`). `smoke` och `windows-prov` bygger det nya projektet med `CARGO_NET_OFFLINE`.
- **Fynd 7:** varningar i SDK:t är tysta i projektet, `build.rs` stannar på en `mod` den inte känner igen, `vy-dev build`
  kontrollerar igen efter `rustup`, och licensen ligger i mappen. `serve` bygger om efter `upgrade`.

Nya prov: `an_older_project_is_brought_to_the_kit`, `a_manifest_keeps_what_is_the_projects` och
`what_is_theirs_is_not_thrown_away`.
