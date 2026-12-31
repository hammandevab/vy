# mitt-spel – ett spel i Vy

Det här är ett helt litet spel att göra om till sitt eget. En kulle med en stig, en figur som går, rusar,
hoppar, rullar undan, parerar och hugger tre gånger i rad, vakter som varnar innan de slår, upp till fyra i samma rum, paus,
ljud, sparning, telefon och handkontroll. Allt det fungerar från början. **Ändra en sak i taget och
kör proven emellan**, så vet du alltid vad som gick sönder.

Sidan är en WebAssembly-modul som ritar sig själv genom Vy. Ingen HTML, ingen CSS, ingen JavaScript.

## Var allt finns

| Fil | Vad |
| --- | --- |
| `rules/src/lib.rs` | spelet: världen, vad en spelare kan be om, och ett steg (60 i sekunden) |
| `rules/src/guards.rs` | vad motståndarna gör |
| `rules/src/hill.rs` | platsen: hur hög marken är och vad som står där |
| `rules/src/tests.rs` | fem som spelar spelet utan bild, från den sämsta till den bästa |
| `room/` | samma regler på servern; inget att ändra |
| `src/lib.rs` | sidan: tangenter in, ett steg, kameran, bilden, menyerna |
| `src/world.rs`, `src/people.rs` | hur platsen ser ut, och vilken ställning varje figur har |
| `src/fx.rs`, `src/sounds.rs` | gnistor, ljus och det som hörs |
| `src/menu.rs`, `src/words.rs` | menyerna, och varje ord på skärmen |
| `src/steg.rs` | hur figurernas steg går, mätt av `vy-dev gait` |
| `src/tests.rs` | sidan utan bild: får allt plats i alla fönster, går det att vinna, sparas det |
| `manifest.json` | namn, bilder och modeller i ordning, vad sidan får göra, telefonens knappar |
| `shots.txt` | bilderna som tas av sidan |

**Regeln som allt vilar på:** det som avgör spelet står i `rules/` och ingen annanstans. Där finns
ingen bild, ingen klocka och ingen slump utom världens egen (`rand` med `seed`). Då blir det likadant
i sidan, på servern och i proven. Sidan ber (`Ask`) och ritar det som blev. `sin`, `sqrt` och liknande
tas ur `vy_rules::math`, aldrig ur `std`: de ger samma svar på alla maskiner.

## Loopen

1. Ändra.
2. `cargo test --workspace` : reglerna spelas igenom och menyerna mäts, på några sekunder.
3. `vy-dev build` : sidan och rummet byggs och kontrolleras, `target/vy-dev/mitt-spel.vyp`.
4. `vy-cli shots target/vy-dev/mitt-spel.vyp shots.txt --out bilder` : bilderna, och vad varje bildruta
   kostade. **Titta på dem.** Lägg till en rad i `shots.txt` för det du nyss gjorde.
5. `vy-dev serve` visar sidan på `vy://localhost:8080/mitt-spel` och bygger om när du ändrar. Rummen är
   med: öppna sidan i två fönster och tryck Spela med andra i båda.

Saknar datorn `vy-dev` och `vy-cli`: `cargo test --workspace` och
`cargo build --release --target wasm32-unknown-unknown` räcker för att veta att det håller, och
värden bygger och kontrollerar resten (`Dockerfile`).

## Vanliga ändringar

- **Hur striden känns:** den är färdig i SDK:t (`vy_sdk::fight`), och spelet väljer vapen: `Arms::SWORD`, `GREATSWORD`,
  `HAMMER`, `SPEAR` eller `FISTS` i `rules/src/lib.rs`, eller en egen `Arms`. Vad vakterna gör och tål står först i `guards.rs`.
- **Ett nytt drag** (ett skott, en förtrollning): en bit till i `Ask::press`, som är 8 (1, 2 och 4 är hugg, rulle och hopp),
  det den gör i `hero_step`, en rad i `ACTS` i `src/lib.rs` och ett ord i `src/words.rs`. Ställningen gör `vy_sdk::moves` av vad
  `Fighter` gör: en egen läggs på figuren i `One::fights` i `src/people.rs`, i stället för `moves.frame` medan draget varar.
  Kan en telefon trycka på det ska det också stå i `manifest.json` under `touch`.
- **En annan plats:** höjden och det som står där i `rules/src/hill.rs`, utseendet i `src/world.rs`.
  Provet `every_place_has_a_way_to_the_top` säger om någon kan fastna.
- **En annan figur:** `vy-dev import figur.glb res --moves res/hjalte.vyt` gör filerna och ger den alla rörelser som
  hjälten har: gå, springa, rusa, hugga, skydda sig, rulla, hoppa och falla. Den behöver bara ett skelett med de vanliga
  namnen (`Hips`, `Spine02`, `RightArm` …, som figurer från Meshy och Higgsfield har). `vy-dev gait res/figur.vyt` mäter
  stegen: skriv talen i `src/steg.rs`. Skriv in filerna i `manifest.json` och `WARES`. Bladet i handen är leden `svärd`
  (`blade` i `src/people.rs`): har din figur inget sådant sätter du dit det den ska hålla vid `RightHand`.
- **Sparat med Vy-ID** finns i pausen. Har spelaren gått vidare både här och på en annan dator frågar sidan vilket
  som ska gälla. Bara den som loggar in får det, och sajten behöver en volym (`docs/RAILWAY.md`).
- **Något mer att spara:** ett fält i `Home`, och en siffra till i `SAVES` med en funktion som läser den
  gamla formen. Gör man inte det senare läggs det gamla åt sidan, det raderas aldrig.
- **Fler i rummet:** `SEATS` i `rules/src/lib.rs`. Provet `two_at_the_same_table_see_the_same` håller
  sidan och servern lika.
- **Ändras `Ask`, `World` eller `Order` när spelet är ute:** höj `VERSION` i `rules/src/lib.rs`, så får
  den som har en gammal sida veta att den ska laddas om.

## Gränser

- En bildruta får kosta högst **8 miljoner** (bränsle). Två över i rad och sidan stängs av. `vy-cli
  shots` skriver den dyraste. Under 5 är bra, då finns det plats för det du inte tänkte på.
- Högst 64 MiB modeller i taget, och hela paketet högst 192 MB. Allt laddas av den som spelar:
  under 20 MB känns snabbt.
- Allt tungt görs en sak i taget medan det laddas (`Page::loads`), aldrig mitt i spelet.
- Ingen funktion i modulen får ha fler än 4 096 förgreningar, och kompilatorn lägger gärna ihop allt som anropas från
  ett enda ställe. Därför står det `#[inline(never)]` vid de stora delarna av `Page::frame`. Gör likadant med dina.
- En textrad som ritas ska också stå i `f.sem.node`, så att den går att läsa upp.
- Texter och knappar ska få plats i alla fönster. `every_text_has_room_in_every_window` säger vilka
  som ligger på varandra, sticker ut eller är för små att trycka på.

## Ut på nätet

`Dockerfile` gör projektet till en egen sajt på en värd som bygger en sådan, till exempel Railway (den finns
inte i ett projekt som gjordes med `--sdk`, som bara går att bygga på den datorn): en push bygger sidan och rummet och visar spelet i en vanlig webbläsare på `/webb/mitt-spel`. Går bygget
inte igenom ligger den förra versionen kvar. Sidan får veta sin adress när den startar; du skriver
den ingenstans. SDK:t ligger i `vy/` och är samma commit som `ARG VY` i `Dockerfile`:
`vy-dev upgrade` byter båda. Läs gärna i mappen, men ändra inget där. Nycklar (`*.key`) hör aldrig hemma i repot.

Figurerna, bilderna och ljuden i `res/` och `src/sounds.rs` följer Vy:s licens och får användas i ditt
spel. Byt dem ändå så snart du kan: det är de som gör att spelet ser ut som ditt.

## Mer att läsa

Allt om motorn står i Vy:s repo på samma commit som verktygen:

- `https://github.com/hammandevab/vy/blob/1eba86edb517fa84a8c06a441dfb91c958f3d3c1/docs/3d-lager/SPEL.md` : fötter som står, kameran, slagets takt, gnistor, ljus.
- `https://github.com/hammandevab/vy/blob/1eba86edb517fa84a8c06a441dfb91c958f3d3c1/docs/BYGGHANDBOK-NY.md` : hela handboken, med varje funktion.

Når du inte nätet ligger samma filer på datorn efter första bygget, under
`~/.cargo/git/checkouts/vy-*/*/docs/` (på Windows `%USERPROFILE%\.cargo\git\checkouts`).
