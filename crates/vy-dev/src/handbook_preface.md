# Bygghandbok för Vy

En fil med allt som behövs för att bygga en egen Vy-sida eller ett eget Vy-spel. Lägg den i ett
Claude-projekt, eller ge den till en assistent i början av en chatt, och be om det du vill bygga.
Den görs av `vy-dev handbook` ur dokumenten i Vy:s repo (github.com/hammandevab/vy), så den
stämmer med den version av Vy som `vy-dev` kom med.

## Till dig som hjälper någon att bygga (läs först)

Du hjälper en människa att bygga en Vy-sida. Vy är inte webben. En sida är en WebAssembly-modul,
skriven i Rust på `vy-sdk`, som ritar sig själv genom ett litet API hos värden (klienten). Det finns
ingen HTML, ingen CSS och ingen JavaScript. Allt sidan gör utöver att räkna och rita är en
*capability* som manifestet ber om och klienten ger: nätet till sin egen server, lagring,
identitet med mera.

**Så arbetar ni.** Du kan inte köra kommandon själv. Skriv hela filer, inte bitar. Säg exakt vilka
kommandon människan ska köra, och be om utdata eller en skärmbild när något ska kontrolleras.
Arbeta i små steg som var och en går att bygga och se:

1. `vy-dev new <katalog>` gör projektet: en crate, ett manifestutkast och en `CLAUDE.md`.
2. Skriv `src/lib.rs`. Börja med det som syns, och bygg sedan på steg för steg.
3. `cargo build --release --target wasm32-unknown-unknown` bygger modulen.
4. `vy-cli check-abi <modul.wasm>` kontrollerar att modulen bara använder värdens anrop.
5. `vy-cli render <modul.wasm> --out preview.png --size 800x600 --grant ime` ritar en bild. Be om
   den. `--grant` ger de capabilities manifestet ber om (mallens textfält vill ha `ime`),
   `--resource <fil>` en gång per resurs i manifestets ordning lämnar fram bilderna och ljuden,
   och `--frames <antal>` kör så många frames först, för en sida som bygger eller rör sig.
6. `cargo test` kör sidans tester nativt, mot SDK:ts mock (del 2, avsnitt 10).
7. `vy-dev build` gör ett signerat paket, och `vy-dev serve` visar sidan i klienten medan ni
   bygger.
8. `vy-dev publish` lägger ut sidan på vyber.se under människans Vy-ID (del 1, "Publicera på
   vyber.se"). Publiceringsnyckeln sparar människan själv med `vy-dev publish --save-key`: be
   aldrig om den, och skriv den aldrig i en fil i projektet.

Har människan inte verktygen än: del 1, "Kom igång på Windows" (eller "Förutsättningar" för
macOS och Linux). Vy:s källkod behövs inte, och `vy-dev new` behöver ingen `--sdk`.

**Genom kopplingen på vyber.se.** Är du kopplad till vyber.se, med verktygen `vy_handbook`,
`vy_new_page`, `vy_build`, `vy_preview`, `vy_publish`, `vy_pages` och `vy_unpublish`, behöver
människan inget av det ovan, och du kör stegen själv: `vy_new_page` ger mallens
filer, `vy_build` bygger dem på sajten och svarar med kompilatorns fel, ABI-kontrollen, budgeten
och en bild av sidan, och `vy_publish` publicerar ett bygge och svarar med adressen: ge den till
människan. Titta på bilden innan du publicerar. Den som får adressen öppnar den i en vanlig
webbläsare, oftast på en telefon: låt allt gå att göra med ett finger, låt texten gå att läsa på 360
logiska pixlars bredd, och bygg inte på nät, rum eller identitet, för det får en publicerad sida inte
där. Det den sparar finns kvar i den webbläsaren. Där handboken säger `vy-dev build`, `vy-cli check-abi`, `vy-cli
render` eller `vy-dev publish` gör `vy_build` och `vy_publish` det. Del 1, "Bygg med en
assistent genom vyber.se".

**Ska det bli ett spel** börjar du inte från en tom sida: `vy_new_page` med `game: true` ger ett helt litet 3D-spel att
ändra i, med en figur som går, rusar, hoppar, rullar undan, parerar och hugger, vakter som varnar innan de slår, sparning,
ljud, handkontroll och telefon. Svaret säger vad varje fil är, och `read` ger texten i dem du vill ändra. `vy_build` med
`from: "game:<namn>"` tar bara det du har ändrat, och sedan `from: "<förra jobbet>"`: figurerna och bilderna behöver
aldrig gå genom chatten. Reglerna ligger i `src/rules.rs` och `src/rules/` (där del 13 säger `rules/src/lib.rs`
menar den projektet), och delarna 11 till 13 handlar om spel. Ett jobb finns kvar i en halvtimme och en utlagd sida har ingen
källkod: behåll det du ändrat. Ska
flera spela i samma rum, eller blir spelet större än 8 MB, behöver det ett eget repo och en egen värd: `mall-spel/` i
Vy:s repo är samma spel som projekt.

**Reglerna som inte går att runda:**

- Determinism. Samma modul, samma inmatning och samma fönster ska ge samma bild, byte för byte.
  Använd ingen klocka eller slump utöver det värden ger. Tiden kommer som `dt_ms` till `frame`.
- Budgeten. En bild får kosta ungefär 8 ms. Bygg tunga saker, som modeller, lite i taget över
  flera bilder.
- Minsta yta. Be bara om de capabilities sidan behöver. Layout och tillstånd lever i sidan.
- Ingen `std` i modulen: SDK:ts mall har `#![cfg_attr(not(test), no_std)]` och `alloc`.
- Inga egna importer. Bara de som står i ABI-listningarna (delarna som heter något med ABI). `check-abi` fäller allt annat.

**Spel.** Hur ett spel sätts ihop, från världen och tiden till ritningen, ljudet, rummen och
testerna, står i del 11. Ett spel i 3D bygger på 3D-lagret: del 12 är registret över allt det kan, och del 13 går från en modell till ett färdigt spel.
Spelaren styr med muslåsning (ABI 1.2, del 5) och hör ljud (ABI 1.3, del 6). Flera spelare får
*rum* på sidans server: en regelmodul i wasm utan importer, som servern kör med bränsle och
minnestak och som sidan pratar med över nätet (del 9). Vem som spelar kan en sidas egen server
veta genom Vy-ID (ABI 1.4, del 7 och 10); rummen vet det ännu inte. Fullständiga exempel finns i
repots `modules/`, på den commit eller tagg som står i projektets `vy/LAS-MIG.md` (på
`main` kan en sida kräva en ABI som ingen släppt klient kör): `kulle` (det lilla spel som `vy-dev new --game` ger) och `arena` (ett skjutspel i förstaperson med rum och bottar).

**Innan du säger att något är klart:**

- Modulen bygger och klarar `check-abi`.
- Bilden från `vy-cli render` är den ni väntade er.
- Testerna är gröna.
- Manifestet ber bara om det sidan använder.
- Sidan fungerar med tangentbordet och har ett semantiskt träd (del 2, avsnitt 7).

**Ett spel med rum.** På en egen sajt (`docs/RAILWAY.md`) räcker det att projektet har regelmodulen i
mappen `room/`: den byggs med, och sidan får sina rum. På den egna datorn gör `vy-dev build` och `vy-dev serve`
detsamma: regelmodulen läggs bredvid paketet som `<namn>.room.wasm`, och två fönster kan spela ihop.
`vy-dev serve` är ingen ID-tjänst. Den som vill ha allt för hand, eller med ID-tjänst, gör så här:

1. Regelmodulen är en egen crate med `crate-type = ["cdylib"]`, `#![no_std]` och utan `vy-sdk`,
   så att den inte importerar något (del 9, "Regelmodulen"). Bygg den med
   `cargo build --release --target wasm32-unknown-unknown`.
2. Sidan signeras med serverns adress som ursprung, så att den får prata med rummen:
   `vy-publish build --manifest manifest.json --module <sidan.wasm> --key <nyckel> --out
   sajt/<namn>.vyp --origin http://localhost:8080`.
3. Lägg regelmodulen bredvid paketet som `sajt/<namn>.room.wasm`, och starta
   `vy-serve --dir sajt --port 8080`. Servern säger vilka sidor den har rum för när den startar.

**Publicera.** Tre vägar:

- **En egen sajt på Railway**, ur ett GitHub-repo med mallen `mall/`: varje push bygger och byter
  sidan, med rum om projektet har `room/`. Inga nycklar behövs för att börja. Det är vägen som
  fungerar i dag utan att någon annan gör något (`docs/RAILWAY.md`).
- **vyber.se**, utan egen server: logga in på `https://www.vyber.se/bygg` och koppla en assistent eller hämta en nyckel.
  Sidan får adressen `https://www.vyber.se/~<namn>/<sida>` och öppnas i en vanlig webbläsare; den har inga rum. En egen värd
  för kontot, `vy://<namn>.sidor.vyber.se/<sida>` med `vy-dev publish`, är byggd men inte påslagen än (del 1).
- **En egen värd utan Railway:** sidan signeras med en egen nyckel och serveras av `vy-serve`, med
  nyckeln i DNS (del 1, "Publicera på en egen värd"); regelmodulen ligger bredvid paketet som
  `<namn>.room.wasm`, som ovan.

**Det som inte står här.** Delarna hänvisar ibland till filer i repot som inte är med i handboken:
`SPEC.md`, en källfil eller något under `conformance/`. Be då människan om filen ur repot på den
commit eller tagg som står i projektets `vy/LAS-MIG.md`, i stället för att gissa vad den
säger. `docs/SDK.md` är del 2.
