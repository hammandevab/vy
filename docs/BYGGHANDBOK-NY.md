# Bygghandbok för Vy, med det nyaste

En fil med allt som behövs för att bygga en egen Vy-sida eller ett eget Vy-spel. Lägg den i ett
Claude-projekt, eller ge den till en assistent i början av en chatt, och be om det du vill bygga.
Den görs av `vy-dev handbook --newest` ur dokumenten i Vy:s repo (github.com/hammandevab/vy), så den
stämmer med den version av Vy som `vy-dev` kom med.

**Vilken handbok ska du ha?** Det finns två, och de har samma arton delar först, med allt som är låst
(ABI 1.0–1.10): figurer med skelett, många saker i en ritning, vatten, väder och tecknat ljus, ljud med plats och
musik i lager. Del 12 är registret över allt en 3D-scen kan ha, och del 13 visar hur det blir ett spel.

- **BYGGHANDBOK.md** är för en sida som ska visas i VyberWeb.
- **Den här** har dessutom vägen med en egen sajt (del 19), där en vanlig webbläsare visar sidan. Den
  får också det som är under arbete, när något är det. I dag är inget det.

Tre saker följer med det nyaste:

- **Det kan ändras.** Sidan byggs mot en bestämd Vy: SDK:t i mappen `vy/` och verktygen i `Dockerfile`
  (`ARG VY=…`) är från samma commit, och `vy-dev upgrade` byter båda på en gång. Den här handboken gäller
  den commit den ligger på. Läs därför den som hör till ditt projekt:
  `https://github.com/hammandevab/vy/blob/<commit>/docs/BYGGHANDBOK-NY.md`, med commiten som står i
  `vy/LAS-MIG.md`.
- **VyberWeb måste ha sidans ABI.** En sida för ABI 1.6–1.10 visas från v0.9.0; en äldre VyberWeb visar
  sidans reservtext, eller att den inte kan läsa sidans manifest.
- **Webbläsaren har inte riktigt allt.** På en egen sajt når sidan bara sin egen sajt: sina rum och det den
  sparar per konto. Brev (`messaging`) och urklipp finns inte där. Skriv
  alltid en väg med tangenter och mus: alla har ingen handkontroll.

## Så arbetar ni när inget är installerat

Det här är vägen för den som bara har en webbläsare, en egen Claude, ett konto på GitHub och ett på Railway.
Avsnittet efter det här beskriver samma arbete med verktygen på den egna datorn.

1. **Repot.** Ett eget repo med innehållet i mappen `mall/` ur Vy:s repo, eller `mall-spel/` om det ska bli ett
   spel: den är ett helt litet 3D-spel med rum för fyra att ändra i. Assistenten måste kunna skriva i
   repot (Claude Code på webben eller Claude med GitHub kopplat). Kan den inte det skriver den hela filer
   här, och människan lägger in dem på GitHub själv: *Add file → Create new file*.
2. **Railway** bygger repot och ger en adress (del 19, "Kom igång"). Gör det först, med mallen som den är, så
   att ni vet att kedjan håller innan något eget finns i den.
3. **En sak i taget.** Assistenten ändrar `src/lib.rs`, och manifestet när det behövs, och pushar. Bygget på
   Railway är kontrollen: det kompilerar, prövar ABI:t och manifestet, och provkör sidan i några bilder.
   Kompilerar den inte, eller stämmer inte manifestet, ligger den förra sidan kvar. Be då om de sista raderna
   ur *Build Logs*.
4. **Läs raderna som börjar med `warning:`** i samma logg, också när bygget gick igenom.
   - `warning: a frame was drawn only in part`: ett fel mitt i en bild gjorde att resten av den inte ritades.
     Bilden kan ändå se hel ut.
   - `over the 8 ms frame budget`: en bild kostar för mycket. Sidan läggs ut ändå, och webbläsaren stoppar den.

   Att inget står där bevisar inte att allt är bra: provkörningen är de första bilderna, och ett spel som laddar
   i hundra bilder har inte hunnit rita sin värld än. Låt därför sidan skriva sitt eget senaste fel i ett hörn
   medan ni bygger.
5. **Titta** på `https://<adressen>/webb/<namn>` och be om en skärmbild. Utan den vet assistenten inte hur det
   blev.
6. **Räkna med väntan.** Första bygget tar lång tid, för då byggs Vy:s verktyg. Sedan tar varje bygge någon minut. Samla det som hör ihop i en
   push, men inte mer än att ni ser vad som gick fel.

Har assistenten en egen dator att köra på, som Claude Code på webben, kan den köra `cargo test` och
`cargo build --release --target wasm32-unknown-unknown` före varje push. Då hittas de flesta felen direkt.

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

## Delarna

1. Arbetsgången: bygga, kontrollera, publicera
2. SDK:t: skriva sidan
3. Värdens anrop: ABI 1.0
4. ABI 1.1: sprites och 3D-lagret
5. ABI 1.2: muslåsningen
6. ABI 1.3: ljud
7. ABI 1.4: identitet
8. ABI 1.5: ljus, glas och linjärt ljus
9. Rum för flera spelare
10. Vy-ID
11. Ett spel från grunden
12. Grafikmotorn: allt en 3D-scen kan ha
13. Ett tecknat 3D-spel från början till slut
14. ABI 1.6: hur ljuset faller
15. ABI 1.7: Brev
16. ABI 1.8: förseglad text
17. ABI 1.9: figurer, många av dem, och handkontroll
18. ABI 1.10: ljud i rymden
19. En egen sajt på Railway


# Del 1: Arbetsgången: bygga, kontrollera, publicera

## Bygga en Vy-sida

En Vy-sida är en Rust-crate på `vy-sdk` som byggs till en WebAssembly-modul och beskrivs av ett
manifestutkast. Det finns två sätt att bygga en: **för hand**, med loopen bygg → kontrollera →
rendera → titta, och **med Studio**, där `vy-dev serve` kör Claude Code i projektet och sidan visas i
Vy medan den byggs. Båda börjar med `vy-dev new`.

### Förutsättningar

- Rust via rustup (https://rustup.rs). Målet för moduler hämtar `vy-dev build` själv första gången. Utan Rust
  bygger sajten sidan åt dig (se "Bygga utan Rust").
- `vy-dev`, `vy-cli` och klienten i samma katalog, där också `studio.vyp` ligger: på Windows ur
  provbygget (`VyberWeb-Windows-provbygge.zip` på projektets release-sida, där klienten heter
  `VyberWeb.exe` och har det senaste från main), och då behövs inte Vy:s källkod. Releasezippen
  (`vy-<version>-<mål>.zip`, där klienten heter `vy-shell`) har dem också, men den senaste är äldre
  än `vy-dev publish` och `vy-dev handbook` (se "Kom igång på macOS och Linux"). Ur en checkout
  går det också: `cargo build --release -p vy-dev -p vy-cli` och `tools/build_studio.sh` (skriver
  `target/studio.vyp`, där `vy-dev` letar). En sådan `vy-dev` vet inte vilken commit den byggdes
  av: ge `vy-dev new` en `--sdk <checkout>`, eller bygg verktygen med `tools/build_release.sh`, som
  säger det.
- För Studio: Claude Code installerat och inloggat, så att `claude` finns på `PATH` (kör `claude`
  en gång i en terminal och logga in).

### Kom igång på Windows

Det här görs en gång:

1. **Rust:** hämta `rustup-init.exe` från https://rustup.rs och kör den. Frågar den efter Visual
   Studio Build Tools med C++, svara ja och installera dem.
2. **Verktygen:** ladda ner `VyberWeb-Windows-provbygge.zip` från
   https://github.com/hammandevab/vy/releases/tag/provbygge och packa upp den, till exempel på
   skrivbordet. I mappen
   `VyberWeb` ligger klienten `VyberWeb.exe` och verktygen `vy-dev.exe` och `vy-cli.exe`.
3. Öppna **PowerShell**, gå till mappen (`cd` och ett mellanslag, dra mappen till fönstret, Enter)
   och kör:

   ```powershell
   [Environment]::SetEnvironmentVariable("Path", "$PWD;" + [Environment]::GetEnvironmentVariable("Path", "User"), "User")
   ```

   Raden lägger mappen först i `PATH`, så att `vy-dev` och `vy-cli` fungerar var du än
   står.
   Stäng PowerShell och öppna det igen.

Sedan, för varje sida:

```powershell
cd $HOME
vy-dev new min-sida
cd min-sida
vy-dev build
vy-cli render target\wasm32-unknown-unknown\release\min_sida.wasm --out preview.png --size 800x600 --grant ime
vy-dev serve
```

Målet som Rust bygger sidor för hämtar `vy-dev build` själv, en gång, och den gör också kontrollen som `vy-cli check-abi`
gör.

SDK:t ligger i projektet, i mappen `vy/`, så bygget behöver inget nät och ingen annan kod. Modulen heter som projektet, med `_` i stället för `-`. Öppna `preview.png` och titta.
`vy-dev serve` bygger om varje gång en fil sparas: starta `VyberWeb.exe` och skriv
`vy://localhost:8080/min-sida` i adressfältet. Med en assistent i en chatt: `vy-dev handbook --out
BYGGHANDBOK.md` och ge den filen till assistenten (avsnittet nedan).

Ett nytt provbygge får du genom att ladda ner zip-filen igen. Packa upp den över den gamla mappen
och svara Ersätt på alla filer. Packar du upp den någon annanstans, gör steg 3 i den nya mappen:
raden lägger den först i `PATH`, så att dess `vy-dev` vinner över den gamlas. Annars pinnar `vy-dev
new` den gamla commiten.

### Kom igång på macOS och Linux

Här finns inget provbygge, och den senaste releasen är äldre än `vy-dev publish` och `vy-dev
handbook`. Till nästa release bygger du verktygen ur en checkout av repot (Rust och Git
behövs; `tools/build_release.sh` säger `vy-dev` vilken commit den är byggd av):

```sh
git clone https://github.com/hammandevab/vy && cd vy
tools/build_release.sh "$(rustc -vV | sed -n 's/^host: //p')" ~/vy-verktyg
```

Lägg sedan `export PATH="$HOME/vy-verktyg:$PATH"` i skalets startfil. Resten är som på Windows, med `/` i sökvägarna och `vy-shell` i stället för
`VyberWeb.exe`.

### Ett spel (ABI 1.10)

```sh
vy-dev new mitt-spel --game          # ett helt litet 3D-spel att ändra i, inte en tom sida
cd mitt-spel
cargo test --workspace               # någon spelar reglerna utan bild, och menyerna mäts i fyra fönster
vy-dev build                         # sidan och dess rum
vy-cli shots target/vy-dev/mitt-spel.vyp shots.txt --out bilder
vy-dev serve                         # två fönster på samma dator kan spela ihop
```

`CLAUDE.md` i projektet säger var allt finns. Spelet kräver ABI 1.10, som VyberWeb har från v0.9.0. Det visas också av
webbvisningen på en egen sajt (`docs/RAILWAY.md`) och av `vy-cli`. Så är det gjort:
`docs/3d-lager/SPEL.md`.

### För hand

```sh
vy-dev new min-sida                  # med SDK:t i vy/; --sdk <vy-checkout> tar det från en checkout
cd min-sida
cargo build --release --target wasm32-unknown-unknown
vy-cli check-abi target/wasm32-unknown-unknown/release/min_sida.wasm
vy-cli render target/wasm32-unknown-unknown/release/min_sida.wasm --out preview.png --size 800x600 --grant ime
vy-dev build                         # utkastet mot modulen och ett signerat paket
```

`vy-cli render` ger sidan de capabilities som `--grant` räknar upp (mallens textfält vill ha
`ime`). En sida med bilder eller ljud får dem med `--resource <fil>`, en gång per resurs i
manifestets ordning; utan dem svarar värden `E_RESOURCE`. `--frames <antal>` kör så många frames
innan bilden tas, för en sida som laddar upp en värld över flera frames eller rör sig.

`vy-dev new` lägger SDK:t i projektet, i mappen `vy/`: `vy-sdk` och det den bygger på, omkring en megabyte källkod, så
som de var i den commit `vy-dev` byggdes av. `vy/LAS-MIG.md` säger vilken. Projektet bygger alltså utan nät, är likadant
på varje dator, och den som undrar hur något fungerar kan läsa det där. Ändra inget i mappen. `vy-dev upgrade` byter den
mot SDK:t i den `vy-dev` du har nu, och `ARG VY` i `Dockerfile` med den; ett äldre projekt som hämtade SDK:t från GitHub
förs över på samma sätt. Saknas mappen lägger `vy-dev build` dit den. Med `--sdk` blir det en sökväg till `crates/vy-sdk`
i en checkout i stället.

Titta på `preview.png`, ändra `src/lib.rs`, börja om. Projektets `CLAUDE.md` har hela loopen, reglerna och ett sammandrag av SDK:t; den gäller för
människor också. Hela guiden till SDK:t och dess komponenter (`vy_sdk::ui`) står i
[`docs/SDK.md`](SDK.md).

### Publicera på vyber.se

`vy-dev publish` lägger ut sidan på vyber.se under ditt Vy-ID, utan egen server och utan egen DNS.
Adressen blir `vy://<namn>.sidor.vyber.se/<sida>`: `<namn>` är ditt Vy-ID-kontos namn med `_`
utbytt mot `-` (kontot `ada_l` publicerar på `ada-l.sidor.vyber.se`), och `<sida>` är projektets
namn, det `vy-dev new` gav det. Varje konto har en egen värd, och därmed en egen origin: ingen
annans sida, och inte sajtens egna, når din sidas lagring, och tvärtom.

1. Öppna `vy://www.vyber.se/publicera` i klienten och tryck **Visa mina nycklar**. Klienten frågar,
   i sin egen rad, om sidan får veta vem du är; logga in med ditt Vy-ID och svara Tillåt. Står det
   **Inte påslaget än** tar sajten inte emot användares sidor ännu.
2. Tryck **Ny publiceringsnyckel**. Nyckeln (`vypk_` och 64 hextecken) visas bara den gången: tryck
   Ctrl+C.
3. I en terminal: `vy-dev publish --save-key`, och klistra in nyckeln. Den syns inte medan du
   klistrar, och sparas i klientens datakatalog (`publish.token`, läsbar bara för dig) med sajten
   den är till för; `vy-dev` skickar den aldrig till någon annan sajt. I stället för filen går
   miljövariabeln `VY_PUBLISH_KEY` (för en annan sajt än vyber.se med `VY_PUBLISH_SITE`).
4. I projektet: `vy-dev publish`. Den bygger sidan som `vy-dev build`, signerar den, laddar upp den
   och skriver adressen. Samma kommando byter ut sidan nästa gång. `vy-dev unpublish <sida>` tar
   bort en sida.

En assistent behöver aldrig se publiceringsnyckeln: den står i filen eller i miljön, inte i
projektet. `--to <sajt>` publicerar på en annan sajt som tar emot användares sidor, som en egen
`vy-serve` (`--to http://127.0.0.1:8080` på den egna datorn).

**Två nycklar.** Publiceringsnyckeln låter datorn ändra vad din värd serverar, och tas tillbaka med
**Ta bort** på `publicera`. Signeringsnyckeln (`publish.key` i klientens datakatalog:
`%APPDATA%\vy\` på Windows, `~/Library/Application Support/vy/` på macOS, `~/.config/vy/` på
Linux) signerar sidorna, och `vy-dev publish` gör den första gången. Den första uppladdningen
registrerar den hos sajten, som sedan bara tar emot sidor signerade med den: den som kommer över
en publiceringsnyckel kan ta bort sidor men inte lägga ut något eget. `vy-dev publish` skriver ut
signeringsnyckelns id, och `publicera` visar den registrerade; de ska stämma.

**Spara `publish.key`, och en kopia av den någon annanstans.** Klienten pinnar nyckeln vid första
besöket (SPEC-7.4.4) och glömmer den aldrig. Försvinner den kan du bara trycka **Börja om** på
`publicera`, som tar bort alla dina sidor, tar tillbaka alla publiceringsnycklar och glömmer
signeringsnyckeln. Sedan ser **alla som har besökt dina sidor förut dem utan rättigheter, för
alltid**; bara nya besökare får dem som förut. Gör en ny publiceringsnyckel efteråt.

**Gränser:**

| | Gräns |
| --- | --- |
| Ett paket | 8 MiB, och 32 MiB uppackat |
| Sidor per konto | 20 |
| Paket per konto, sammanlagt | 32 MiB |
| Uppladdningar | 30 i timmen per konto, en åt gången |
| Publiceringsnycklar | fem per konto |
| En sidas namn | `a`–`z`, `0`–`9`, `-` och `_`, 1–64 tecken, börjar med bokstav eller siffra, inte `index` |
| Kontots namn | inte `www`, `id`, `api`, `mail`, `vy`, `vyber`, `sidor`, `admin`, `static`, `cdn` eller `webb`, och inget som ger en värd som börjar med `xn--`, har `--` på plats 3–4 eller slutar med `-` |

**Vad en sida där får.** Den har ingen egen server: inga rum för flera spelare, ingen ID-tjänst
och inget att nå med `net`. Den får lagring och de andra capabilities manifestet ber om, enligt
klientens vanliga regler, i en klient som känner zonens delegering (SPEC-7.4.9). En äldre klient
ser sidan som en sida vars utgivare inte är bekräftad (SPEC-7.4.7): den går att köra, men utan
lagring. Sajten kan stänga av ett konto som lägger ut något olagligt; dess sidor svarar då 410.

### Bygga utan Rust

Sajten kan bygga sidan åt dig, så att du inte behöver Rust på datorn, bara `vy-dev` och en
publiceringsnyckel (som under "Publicera på vyber.se"). Står det att sajten inte bygger sidor är det
inte påslaget där än.

```sh
vy-dev build --remote                # byggs på sajten; modulen och en bild hamnar i target/vy-dev/
vy-dev publish --remote              # byggs på sajten och publiceras
```

`vy-dev` skickar projektets egna filer: varje `.rs` under `src/`, `manifest.json`, resurserna det
namnger och filerna under `res/` (data som koden tar in med `include_bytes!("../res/…")`). Inte
`Cargo.toml`: sajten bygger med `vy-sdk` och ingenting annat, med mallens inställningar. En annan
fil under `src/` än Rust skickas inte, och ett beroende utöver `vy-sdk` finns inte där; `vy-dev`
säger det innan något skickas. En symbolisk länk skickas aldrig: `vy-dev` vägrar den och säger vilken,
eftersom den kan leda ut ur projektet; lägg filen själv där. Tillbaka kommer kompilatorns utdata, ABI-kontrollen, bildrutornas
kostnad (SPEC-13.4.1) och en bild av sidan (`--size 1024x768` för en annan storlek).

**Vem signerar.** Ett konto har en signeringsnyckel. Var din första sida byggd på sajten signerar
sajten den, och alla senare, med en nyckel den håller för ditt konto; då behövs ingen `publish.key`.
Var din första sida publicerad med `vy-dev publish` och din egen `publish.key` behåller kontot den:
`vy-dev publish --remote` hämtar då modulen och signerar den på din dator, med den `publish.key` som
finns där (på en annan dator: kopiera den dit först). Sajten prövar själv modulen mot ABI:t innan
den signerar något. Att byta mellan dem är
**Börja om** på `publicera`, med det det kostar.

**Gränser:**

| | Gräns |
| --- | --- |
| Filerna | högst 64 källfiler, 1 MiB källkod och 8 MiB resurser och data |
| Byggen | 20 i timmen och 100 om dygnet per konto, ett åt gången |
| Ett bygge | 120 s processortid, 180 s i allt |
| Resultatet | sparas på sajten i 30 minuter |

### Publicera på en egen värd

`vy-dev build` signerar med utvecklarnyckeln och räcker på din egen dator. En sida som andra ska
öppna från din egen server signeras med en nyckel du själv förvarar och serveras av `vy-serve`:

```sh
vy-publish keygen --out min.key          # skriver också min.key.pub; förvara min.key som ett lösenord
vy-dev build --key min.key --out sajt/min-sida.vyp
vy-publish inspect sajt/min-sida.vyp --public-key min.key.pub   # innehållet, och att signaturen gäller
vy-serve --dir sajt --port 8080 --public-key min.key.pub
vy-shell vy://localhost:8080/min-sida
```

`vy-serve` serverar varje `<namn>.vyp` i katalogen som `vy://<värd>/<namn>`, och nyckeln på
`/.well-known/vy-key`. Den lyssnar på alla nätverkskort, eftersom den är till för en värd på nätet;
`--bind 127.0.0.1` håller den till den egna datorn. På `localhost` litar klienten på nyckeln vid
första besöket. På en riktig värd ska nyckeln dessutom stå i DNS, som TXT-posten
`_vy.<värd>` med värdet `v=vy1; k=<innehållet i min.key.pub>` (SPEC-7.4.5); utan den körs sidan i
begränsat läge, utan capabilities. Det enda undantaget: saknas posten helt får en sida som bara
begär `net` till sin egen server fråga användaren om det (SPEC-7.4.7), som på ett delat värdnamn
där ingen post går att lägga. En egen värd är vägen för en sida med rum för flera spelare eller en
egen server.

### Pröva inmatning och sparat tillstånd

En bild utan fönster: `vy-shell --screenshot bild.png --size 800x600 vy://localhost:8080/min-sida`
hämtar sidan som klienten gör och ritar den med adressfält och allt. Det är sidans första bild:
kommandot tar ingen inmatning, och sidan startar med tom lagring.

Inmatning och sparat tillstånd prövas utan fönster med konformansfall: en fil som säger vilka
händelser sidan får (Tab, text, tangenter, pekare, en ny start med den gamla lagringen) och en
bild och ett semantiskt träd att jämföra med. Hur filen ser ut och var den ska ligga står i
[`docs/SDK.md`](SDK.md), avsnitt 10. Fallen kör modulen, inte det signerade paketet från servern;
det finns ännu inget sätt att ge den riktiga klienten inmatning utan fönster. I fönstret sparas
det sidan lagt i sin lagring inom ett par sekunder och när fliken göms, laddas om eller stängs.

### Bygg med en assistent genom vyber.se

Med vyber.se som koppling i claude.ai, ChatGPT eller Claude Code bygger assistenten sidan själv:
den skriver filerna, bygger dem på sajten, tittar på en bild av sidan och publicerar den på
`https://www.vyber.se/~<namn>/<sida>`, som vem som helst öppnar i sin webbläsare. På din dator
behöver du inte installera något. **`https://www.vyber.se/bygg` gör det här åt dig:** logga in där, så får du
länken, och en nyckel om du vill ha en. Kopplingens adress är:

```
https://www.vyber.se/_vy/mcp
```

Svarar adressen 404 tar sajten inte emot användares sidor, eller bygger dem inte, än.

**Lägg till kopplingen.**

- **claude.ai**, och Claude Desktop och mobilen med samma konto: **Customize > Connectors**, **Add
  custom connector**, skriv adressen ovan som serverns adress, låt OAuth-fälten under **Advanced
  settings** vara tomma och tryck **Add**. Tryck sedan **Connect**. Free-planen har plats för en
  egen koppling. På Team och Enterprise lägger en ägare till den under **Organization settings >
  Connectors**, **Add**, **Custom**, och var och en trycker **Connect** under **Customize >
  Connectors**. I en chatt slås kopplingen på och av under **+**, **Connectors**.
- **Claude Code**: `claude mcp add --transport http vyber https://www.vyber.se/_vy/mcp`, sedan `/mcp`
  i Claude Code, välj `vyber` och logga in. Eller med en nyckel från `/bygg`, i en enda rad: samma
  kommando och `--header "Authorization: Bearer vybk_…"` sist. Nyckeln gäller i ett år och öppnar bara
  kopplingen; lägg den inte i ett repo.
- **ChatGPT**: slå på utvecklarläget (Developer mode) och lägg till en egen MCP-server med adressen
  ovan och OAuth som inloggning. Menyernas namn ändras ofta; OpenAI:s guide om Developer mode
  säger var de står nu. ChatGPT frågar före varje verktyg som ändrar något.

**Godkänn den.** När assistenten kopplas öppnas en sida på vyber.se i webbläsaren. Logga in med ditt
Vy-ID om du inte redan är det. Sidan säger vem som frågar och vad den får: bygga sidor, lägga ut dem i ditt
namn och ta bort dem. Tryck **Tillåt**, så skickas du tillbaka till assistenten. Tillåt bara det du själv
just började.

Har du ditt konto i VyberWeb och inte i webbläsaren: välj koden från VyberWeb på inloggningssidan, öppna
`vy://www.vyber.se/koppla`, skriv koden, tryck **Granska koden** och sedan **Godkänn**. Du skriver aldrig
ett lösenord till Vy-ID i webbläsaren.

**Verktygen.**

| Verktyg | Gör | Ändrar något |
| --- | --- | --- |
| `vy_handbook` | handboken, en del i taget | nej |
| `vy_new_page` | mallens filer, `src/lib.rs` och `manifest.json`; med `game` ett helt litet 3D-spel i stället | nej |
| `vy_build` | bygger filerna på sajten (med `from` bara de ändrade, resten ur ett tidigare bygge eller spelmallen) och väntar på bygget: kompilatorns utdata, ABI-kontrollen, utkastet och bildrutorna mot 8 ms, och en bild av sidan | nej, men ett bygge räknas |
| `vy_preview` | ett bygge igen: väntar på det, eller ritar det i en annan storlek | nej |
| `vy_publish` | publicerar ett bygge som en sida på din adress | ja |
| `vy_pages` | din adress och dina sidor | nej |
| `vy_unpublish` | tar bort en sida | ja |

**Vad assistenten får.** En egen token, som gäller en timme och förnyas av assistenten, och bara
verktygen ovan för ditt eget konto: dina byggen och sidorna på din adress. Den når inte ditt Vy-ID,
inte det sajtens sidor sparar åt dig och inte Brev, och inget annat på sajten tar emot den. Sajten
sparar bara SHA-256 av den. Ett konto har högst fem assistenter. `vy://www.vyber.se/publicera`
listar dem, med när var och en kopplades och användes senast, och tar bort en; ett nytt lösenord
och **Börja om** tar bort alla.

**Vem signerar.** Det assistenten publicerar signerar sajten med nyckeln den håller för ditt konto,
som under "Bygga utan Rust". Har ditt konto en egen `publish.key` publicerar assistenten inget åt
det, och säger det: då publicerar du med `vy-dev publish --remote`, eller börjar om på `publicera`.

**Gränser:**

| | Gräns |
| --- | --- |
| Assistenter | fem per konto |
| Koden | gäller i tio minuter |
| Ett verktyg | väntar på ett bygge i högst 200 s; claude.ai väntar 240 s |
| Byggen och sidor | som under "Bygga utan Rust" och "Publicera på vyber.se" |

### Med en assistent i en chatt

Med kopplingen ovan läser assistenten handboken själv (`vy_handbook`). Utan den skriver
`vy-dev handbook --out BYGGHANDBOK.md` hela bygghandboken i en fil: hur man arbetar,
den här guiden, SDK:t, ABI-listningarna och rummen och Vy-ID. Lägg den i ett Claude-projekt, eller
ge den till en assistent i början av en chatt, och be om sidan eller spelet. Assistenten skriver
filerna och säger vilka kommandon du ska köra; utan Rust på datorn är det `vy-dev build --remote`
och `vy-dev publish --remote` (se "Bygga utan Rust"). Handboken för den senaste versionen ligger
också i repot, i `docs/BYGGHANDBOK.md`.

### Med Studio

```sh
cd min-sida
vy-dev serve                         # bygger, bevakar filerna, serverar sidan och Studio
```

Öppna `vy://localhost:8081/` i Vy. Skriv ett uppdrag ("gör en sida som visar dagens väder"), tryck
**Kör**. Agentens text och verktyg syns i Studio, byggloggen bredvid, och sidan under utveckling
öppnas från länken (`vy://localhost:8080/min-sida`). `vy-dev` bygger om när en fil sparas och efter
varje körning; **Kör** blir **Stoppa** medan agenten arbetar, **Bygg om** bygger direkt.

### Portar och origins

| Adress | Vad | Varför |
| --- | --- | --- |
| `vy://localhost:8080/<namn>` | sidan under utveckling (origin A) | egen origin: `net` beviljas bara mot den utan fråga (SPEC-8.2.3, SPEC-9.5.1) |
| `vy://localhost:8081/` | Studio och dev-API:t (origin B) | API:t startar Claude Code med din inloggning och ska inte nås av sidan du bygger |

`vy-dev serve` binder bara `127.0.0.1`. API:t kräver dessutom en nyckel som byts vid varje start och
bara finns i Studio och på `api:`-raden i terminalen. Ber en sida under utveckling om nät mot
`localhost:8081`: säg nej. Andra portar: `vy-dev serve --port 8090 --studio-port 8091`; Studio
följer med. Utvecklarnyckeln skapas första gången `vy-dev build` eller `vy-dev serve` körs utan
`--key`, i klientens datakatalog: `%APPDATA%\vy\dev.key` på Windows,
`~/Library/Application Support/vy/dev.key` på macOS och `~/.config/vy/dev.key` på Linux
(`$XDG_CONFIG_HOME/vy/` om den är satt). `--key <fil>` eller `VY_DEV_KEY` väljer en annan.

### Felsökning

- **"starting claude … is Claude Code installed and on PATH?"** – `claude` hittas inte. Installera
  Claude Code, eller ange kommandot: `--agent-cmd "C:\sökväg\claude.cmd"` eller miljövariabeln
  `VY_AGENT_CMD`. På Windows hittas `claude.cmd` och `claude.exe` via `PATHEXT`.
- **Agentens logg säger "fel: API Error …" eller om inloggning** – logga in i Claude Code (`claude`
  i en terminal) och kör igen.
- **Status "fel"** – byggloggen visar varför; sidan från senaste lyckade bygge serveras vidare. Spara
  en rättelse eller tryck **Bygg om**. "can't find crate for `core`" betyder att wasm-målet saknas:
  `rustup target add wasm32-unknown-unknown`.
- **"cannot listen on 127.0.0.1:8080"** – porten är upptagen, oftast av en annan `vy-dev serve`.
  Stoppa den eller välj andra portar.
- **"no studio.vyp next to this binary"** – lägg `studio.vyp` bredvid `vy-dev`, kör
  `tools/build_studio.sh`, eller ange `--studio <fil>`. API:t svarar ändå.
- **Studio säger 403** – sidan är öppnad från en tidigare körning; nyckeln byts vid varje start.
  Ladda om `vy://localhost:8081/`.
- **`vy-dev publish` säger "publishes no users' pages (404)"** – sajten tar inte emot användares
  sidor (än); `publicera` säger då "Inte påslaget än".
- **"the publishing key is not known here" (403)** – nyckeln är borttagen eller gjord på en annan
  sajt: gör en ny på `publicera` och spara den med `vy-dev publish --save-key`.
- **"the account's pages are signed with another key" (403)** – `publish.key` är inte den som
  registrerades. Lägg tillbaka kopian; finns ingen, se "Börja om" under "Publicera på vyber.se".
- **"too many uploads this hour" (429), "at most … pages" (409), "at most … MiB" (413)** –
  gränserna i tabellen under "Publicera på vyber.se"; `vy-dev unpublish <sida>` frigör plats.
- **Det första bygget står still på "Updating git repository"** – cargo hämtar Vy:s repo för
  SDK:t, en gång. Vänta; nästa projekt med samma `vy-dev` bygger utan att hämta.
- **"failed to find commit" eller "revision … not found" när SDK:t hämtas** – `vy-dev` byggdes av en
  commit som inte finns på GitHub (ett eget bygge av en gren som inte är pushad). Gör projektet med
  `--sdk <checkout>` i stället, eller använd verktygen ur en release eller provbygget.
- **Sidan körs i begränsat läge** – klienten har pinnat en annan nyckel för `localhost:8080`
  (SPEC-7.4.2), t.ex. efter en ny `dev.key`. Använd samma nyckel (`--key`) eller låt klienten glömma
  origin.


# Del 2: SDK:t: skriva sidan

## Skriva en Vy-sida med vy-sdk

En guide för den som ska bygga en sida – människa eller agent – och inte har sett Vy förut. Den
förutsätter Rust men inget om Vy. API-referensen är rustdoc för `vy-sdk`: i ett sidprojekt bygger
`cargo doc --no-deps -p vy-sdk` den på ett par sekunder (`target/doc/vy_sdk/index.html`), och i en
checkout lägger `tools/build_docs.sh` den bredvid den här filen. Den normativa texten är `SPEC.md`,
och id:n som `SPEC-10.3.1` pekar dit.

### 1. Tankemodellen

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

### 2. De sex exporterna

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

### 3. Komponenterna (`vy_sdk::ui`)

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

### 4. Capabilities och manifestet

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

#### Sprites: en del av en bild (ABI 1.1)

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

#### 3D-lagret: modeller, en scen och ritningar (ABI 1.1)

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

#### Muslåsning (ABI 1.2)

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

#### Ljud (ABI 1.3)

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

#### Ljud i rymden och musik (ABI 1.10)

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

#### Identitet (ABI 1.4)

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

#### Ljus, glas och linjärt ljus (ABI 1.5)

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

#### Matte, platser, former och figurer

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

#### Figurer som rör sig, och många av dem (ABI 1.9)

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

#### Målade bilder i alla storlekar (ABI 1.9)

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

#### Handkontroll (ABI 1.9)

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

#### Ladda utan att räkna: `store` och `load`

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

#### Det som ligger över spelet: `vy_sdk::hud`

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

#### Ensam eller flera vid samma bord: `Rules` och `Table`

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

### 5. Determinism

Samma modul, samma indata och samma fönster ger samma display list, byte för byte (SPEC-2.1.5).
Det är vad som gör pixeltesterna möjliga.

- Tid bara via `now_ms()` och `dt_ms`, slump bara via `random()`; headless är båda deterministiska
  (SPEC-5.2.11).
- Inga egna klockor, inga globala räknare utanför sidans tillstånd, ingen iteration över en
  `HashMap` (finns inte i `no_std` ändå; använd `BTreeMap` eller `Vec`).
- Mät text med `text_measure` eller använd storleken `f.text` returnerar; gissa aldrig en bredd.

### 6. Budgeten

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

### 7. Tillgänglighet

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

### 8. En hel sida från början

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

### 9. Vanliga misstag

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

### 10. Testa nativt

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

#### Många bilder ur ett bygge

`vy-cli shots sida.vyp lista.txt --out bilder` spelar sidan en gång för varje rad i listan, tar bilderna och
skriver vad den dyraste framen kostade: `meny 844x390@2 until:Spela tap:Spela wait40 shot`. Orden står i
`docs/3d-lager/SPEL.md`, "Bilderna och texterna".

#### Händelser utan fönster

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


# Del 3: Värdens anrop: ABI 1.0

## Vy ABI 1.0 – fryst förteckning

Genererad ur `crates/vy-abi` av `vy-cli abi-dump`; testet `spec_5_3_5_abi_listing_is_frozen` \
i `vy-cli` fallerar när filen avviker från konstanterna. Varje signatur, nummer och kod här \
ändras aldrig inom 1.x (SPEC-5.3.5, SPEC-A.1.1, SPEC-A.2.1, SPEC-A.3.1, SPEC-A.4.1, SPEC-A.5.1, \
SPEC-C.1.1). Normativ text och motiveringar står i `SPEC.md`; detta är registret.

- ABI-version: 1.0 (`abi_version()` returnerar 100).
- Importnamnrymd: `vy` (SPEC-4.2.2). Exporterat minne: `memory` (SPEC-4.2.1).
- Typer: wasm-primitiver `i32`, `i64`, `f32`. Strängar och buffertar är `(ptr: i32, len: i32)` i \
modulens linjära minne, UTF-8 utan nollterminering. Statuskod: 0 = ok, negativ = fel enligt \
tabellen nedan; en `i64` som packar två mått (× 100) är aldrig negativ, så ett negativt \
värde är alltid en felkod (SPEC-5.2.5).

### Exporter (6)

| Funktion | Wasm-typ | Spec |
| --- | --- | --- |
| `vy_init(abi_minor: i32, width: i32, height: i32, scale: f32) -> i32` | `(i32, i32, i32, f32) -> i32` | SPEC-5.1.1 |
| `vy_frame(dt_ms: i32) -> i32` | `(i32) -> i32` | SPEC-5.1.2 |
| `vy_event(kind: i32, a: i32, b: i32, c: i32, d: i32) -> i32` | `(i32, i32, i32, i32, i32) -> i32` | SPEC-5.1.3 |
| `vy_resize(width: i32, height: i32, scale: f32)` | `(i32, i32, f32)` | SPEC-5.1.4 |
| `vy_suspend() -> i32` | `() -> i32` | SPEC-5.1.5 |
| `vy_alloc(size: i32) -> i32` | `(i32) -> i32` | SPEC-5.1.6 |

### Importer (32)

| Funktion | Wasm-typ | Grupp |
| --- | --- | --- |
| `abi_version() -> i32` | `() -> i32` | livscykel (SPEC-5.2.1) |
| `log(level: i32, ptr: i32, len: i32) -> i32` | `(i32, i32, i32) -> i32` | livscykel (SPEC-5.2.1) |
| `request_frame()` | `()` | livscykel (SPEC-5.2.1) |
| `exit(code: i32)` | `(i32)` | livscykel (SPEC-5.2.1) |
| `dl_begin() -> i32` | `() -> i32` | display list (SPEC-5.2.3) |
| `dl_end() -> i32` | `() -> i32` | display list (SPEC-5.2.3) |
| `dl_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: i32) -> i32` | `(f32, f32, f32, f32, f32, i32) -> i32` | display list (SPEC-5.2.3) |
| `dl_text(x: f32, y: f32, w: f32, style_id: i32, ptr: i32, len: i32) -> i64` | `(f32, f32, f32, i32, i32, i32) -> i64` | display list (SPEC-5.2.3) |
| `dl_image(x: f32, y: f32, w: f32, h: f32, resource_id: i32, fit: i32) -> i32` | `(f32, f32, f32, f32, i32, i32) -> i32` | display list (SPEC-5.2.3) |
| `dl_path(ptr: i32, len: i32, color: i32, stroke_w: f32) -> i32` | `(i32, i32, i32, f32) -> i32` | display list (SPEC-5.2.3) |
| `dl_clip_push(x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32` | `(f32, f32, f32, f32, f32) -> i32` | display list (SPEC-5.2.3) |
| `dl_clip_pop() -> i32` | `() -> i32` | display list (SPEC-5.2.3) |
| `text_style(font_resource_id: i32, size_px: f32, weight: i32, color: i32) -> i32` | `(i32, f32, i32, i32) -> i32` | text (SPEC-5.2.5) |
| `text_measure(style_id: i32, max_w: f32, ptr: i32, len: i32) -> i64` | `(i32, f32, i32, i32) -> i64` | text (SPEC-5.2.5) |
| `text_caret(style_id: i32, ptr: i32, len: i32, byte_offset: i32) -> i64` | `(i32, i32, i32, i32) -> i64` | text (SPEC-5.2.5) |
| `key_down(code: i32) -> i32` | `(i32) -> i32` | input (SPEC-5.2.6) |
| `ime_begin(x: f32, y: f32, w: f32, h: f32) -> i32` | `(f32, f32, f32, f32) -> i32` | input (SPEC-5.2.6) |
| `ime_end() -> i32` | `() -> i32` | input (SPEC-5.2.6) |
| `fetch_begin(method: i32, url_ptr: i32, url_len: i32, body_ptr: i32, body_len: i32) -> i32` | `(i32, i32, i32, i32, i32) -> i32` | nätverk, capability `net` (SPEC-5.2.7) |
| `fetch_poll(req_id: i32) -> i32` | `(i32) -> i32` | nätverk, capability `net` (SPEC-5.2.7) |
| `fetch_read(req_id: i32, dst_ptr: i32, max: i32) -> i32` | `(i32, i32, i32) -> i32` | nätverk, capability `net` (SPEC-5.2.7) |
| `fetch_cancel(req_id: i32) -> i32` | `(i32) -> i32` | nätverk, capability `net` (SPEC-5.2.7) |
| `state_put(key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | lagring, capability `storage` (SPEC-5.2.9) |
| `state_get(key_ptr: i32, key_len: i32, dst_ptr: i32, max: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | lagring, capability `storage` (SPEC-5.2.9) |
| `state_delete(key_ptr: i32, key_len: i32) -> i32` | `(i32, i32) -> i32` | lagring, capability `storage` (SPEC-5.2.9) |
| `navigate(url_ptr: i32, url_len: i32, replace: i32) -> i32` | `(i32, i32, i32) -> i32` | navigering (SPEC-5.2.10) |
| `link_register(id: i32, x: f32, y: f32, w: f32, h: f32, url_ptr: i32, url_len: i32) -> i32` | `(i32, f32, f32, f32, f32, i32, i32) -> i32` | navigering (SPEC-5.2.10) |
| `now_ms() -> i64` | `() -> i64` | tid och slump (SPEC-5.2.11) |
| `random(dst_ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | tid och slump (SPEC-5.2.11) |
| `clipboard_read(dst_ptr: i32, max: i32) -> i32` | `(i32, i32) -> i32` | urklipp, capability `clipboard` (SPEC-5.2.12) |
| `clipboard_write(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | urklipp, capability `clipboard` (SPEC-5.2.12) |
| `sem_node(id: i32, parent_id: i32, role: i32, x: f32, y: f32, w: f32, h: f32, ptr: i32, len: i32) -> i32` | `(i32, i32, i32, f32, f32, f32, f32, i32, i32) -> i32` | semantik (SPEC-5.2.13) |

### Statuskoder

| Kod | Namn |
| --- | --- |
| 0 | `OK` |
| -1 | `E_DENIED` |
| -2 | `E_ARG` |
| -3 | `E_OOM` |
| -4 | `E_QUOTA` |
| -5 | `E_RATE` |
| -10 | `E_DL_STATE` |
| -11 | `E_DL_FULL` |
| -12 | `E_DL_CLIP` |
| -20 | `E_RESOURCE` |
| -21 | `E_STYLE` |
| -30 | `E_ORIGIN` |
| -31 | `E_NET` |
| -32 | `E_TOO_LARGE` |
| -40 | `E_GESTURE` |

### Argumentvärden

`log.level` (`vy_abi::level`, SPEC-5.2.1); ett annat värde loggas som 3 (`error`):

| Nivå | Namn |
| --- | --- |
| 0 | `debug` |
| 1 | `info` |
| 2 | `warn` |
| 3 | `error` |

`fetch_begin.method` (`vy_abi::method`, SPEC-5.2.7); ett annat värde ger `E_ARG` utan \
nätverksanrop:

| Värde | Metod |
| --- | --- |
| 0 | `GET` |
| 1 | `POST` |
| 2 | `PUT` |
| 3 | `DELETE` |

`text_style.font_resource_id` under 0 är en inbyggd typsnittsroll (`vy_abi::font`, \
SPEC-6.4.2); 0 är modulen och ett positivt id en typsnittsresurs i paketet (SPEC-4.5.1):

| Resurs-id | Roll |
| --- | --- |
| -1 | `sans` |
| -2 | `serif` |
| -3 | `mono` |
| -4 | `ui` |
| -5 | `emoji` |

`text_style.weight` är 1–1000 som i CSS (400 normal, 700 fet; `vy_abi::weight`); ett värde \
utanför klampas, och värden ritar med det snitt vars vikt ligger närmast, vid lika avstånd \
det tyngre (SPEC-5.2.5).

### Händelsetyper (`kind` i `vy_event`)

| Kind | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 1 | `POINTER_MOVE` | x × 100 | y × 100 | knappar | modifierare |
| 2 | `POINTER_DOWN` | x × 100 | y × 100 | knapp | modifierare |
| 3 | `POINTER_UP` | x × 100 | y × 100 | knapp | modifierare |
| 4 | `SCROLL` | dx × 100 | dy × 100 | 0 pixlar / 1 rader | modifierare |
| 5 | `KEY_DOWN` | keycode (USB HID) | modifierare | repeat | - |
| 6 | `KEY_UP` | keycode | modifierare | - | - |
| 7 | `TEXT_INPUT` | ptr | len | - | - |
| 8 | `IME_COMPOSE` | ptr | len | markör | - |
| 9 | `POINTER_LEAVE` | - | - | - | - |
| 10 | `FOCUS` | nod-id | 1 in / 0 ut | 0 mus / 1 tangentbord | - |
| 20 | `FETCH_DONE` | req_id | HTTP-status eller negativ felkod | bytes | - |
| 30 | `VISIBILITY` | 1 synlig / 0 gömd | - | - | - |
| 31 | `BUDGET` | ms använt | ms tillåtet | 1 = sista varningen | - |
| 32 | `CAPABILITY` | capability-id | 1 beviljad / 0 återkallad | - | - |

Tangenter värden själv agerar på (USB HID, `vy_abi::key`): Tab 43 (0x2B; blir `FOCUS` och når \
aldrig modulen, bakåt med Skift som modifierarbit 1; skifttangenterna är 225 vänster och 229 \
höger), Enter 40 (0x28) och Escape 41 (0x29) (levereras som `KEY_DOWN`) (SPEC-10.3.1).

### Pekarknappar (`c` i `POINTER_DOWN` och `POINTER_UP`; bitar i `POINTER_MOVE`)

| Knapp | Namn | Bit i `POINTER_MOVE.c` |
| --- | --- | --- |
| 1 | primär | 1 |
| 2 | sekundär | 2 |
| 3 | mitten | 4 |
| 4 | bakåt | 8 |
| 5 | framåt | 16 |

`POINTER_DOWN` och `POINTER_UP` bär knappen i `c`; `POINTER_MOVE` bär en mask där bit \
`n − 1` är satt för varje nedtryckt knapp `n` (`vy_abi::button`, SPEC-A.2.2).

### Semantiska roller

| Roll | Namn | Fokuserbar |
| --- | --- | --- |
| 1 | `text` | nej |
| 2 | `heading` | nej |
| 3 | `link` | ja |
| 4 | `button` | ja |
| 5 | `textbox` | ja |
| 6 | `checkbox` | ja |
| 7 | `radio` | ja |
| 8 | `list` | nej |
| 9 | `listitem` | nej |
| 10 | `image` | nej |
| 11 | `table` | nej |
| 12 | `row` | nej |
| 13 | `cell` | nej |
| 14 | `nav` | nej |
| 15 | `main` | nej |
| 16 | `region` | nej |
| 17 | `dialog` | nej |
| 18 | `menu` | nej |
| 19 | `menuitem` | ja |
| 20 | `tab` | ja |
| 21 | `tabpanel` | nej |
| 22 | `progress` | nej |
| 23 | `slider` | ja |
| 24 | `separator` | nej |

### Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 1 | `net` |
| 2 | `storage` |
| 3 | `clipboard` |
| 4 | `hires_time` |
| 5 | `ime` |
| 6 | `persist_frame` |

### Modifierarbitar

| Bit | Tangent |
| --- | --- |
| 1 | Skift |
| 2 | Ctrl |
| 4 | Alt / Option |
| 8 | Meta (Cmd / Win) |

### Display list-opkoder

Varje post är en `u8`-opkod följd av fasta fält, little-endian; koordinater `f32` i logiska \
pixlar, färger `u32` som `0xRRGGBBAA`; `fit` är 0 cover, 1 contain, 2 stretch; \
path-kommandon är 9 byte (`u8` typ: 0 moveTo, 1 lineTo, 2 quadTo, 3 close; två `f32`) \
(SPEC-C.1.1, SPEC-C.1.2).

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x01 | `RECT` | x, y, w, h, radius: f32; color: u32 | 25 |
| 0x02 | `TEXT` | x, y, max_w: f32; style_id: u16; len: u16; utf8[len] | 17 + len |
| 0x03 | `IMAGE` | x, y, w, h: f32; resource_id: u16; fit: u8 | 20 |
| 0x04 | `PATH` | color: u32; stroke_w: f32; n: u16; n × (u8 typ + 2 × f32) | 11 + 9n |
| 0x05 | `CLIP_PUSH` | x, y, w, h, radius: f32 | 21 |
| 0x06 | `CLIP_POP` | - | 1 |
| 0xFF | `END` | - | 1 |

Reserverade och aldrig använda i 1.x: 0x07, 0x08.

### Gränser (`vy_abi::limits`)

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| `MAX_OPS_PER_FRAME` | 65536 | opkoder per frame (SPEC-6.1.6) |
| `MAX_CLIP_DEPTH` | 32 | klippstackens djup (SPEC-6.1.4) |
| `FRAME_BUDGET_MS` | 8 | logisk tid per `vy_frame` (SPEC-5.3.3) |
| `MAX_MEMORY_PAGES` | 4096 | största `memory_max` i wasm-sidor (SPEC-8.1.3) |
| `MAX_IMAGE_SIDE_PX` | 8192 | bildsida i pixlar (SPEC-6.5.1) |
| `MAX_LOG_BYTES` | 4096 | `log`-meddelande (SPEC-9.3.2) |
| `MAX_TEXT_BYTES` | 65535 | `dl_text`, `text_measure`, `text_caret` (SPEC-9.3.2) |
| `MAX_PATH_BYTES` | 589815 | `dl_path` (SPEC-9.3.2) |
| `MAX_SEM_TEXT_BYTES` | 4096 | `sem_node`-text (SPEC-9.3.2) |
| `MAX_URL_BYTES` | 2048 | `navigate`, `link_register`, `fetch_begin`-URL (SPEC-9.3.2) |
| `MAX_FETCH_BODY_BYTES` | 1048576 | `fetch_begin`-kropp (SPEC-9.3.2) |
| `MAX_FETCH_RESPONSE_BYTES` | 67108864 | buffrad svarskropp, annars `E_TOO_LARGE` (SPEC-5.2.7) |
| `MAX_OPEN_FETCHES` | 64 | öppna nätverksanrop, därefter `E_RATE` (SPEC-5.2.7) |
| `MAX_STATE_KEY_BYTES` | 256 | `state_*`-nyckel (SPEC-9.3.2) |
| `MAX_STATE_VALUE_BYTES` | 1048576 | `state_put`-värde (SPEC-9.3.2) |
| `MAX_CLIPBOARD_BYTES` | 1048576 | `clipboard_write` (SPEC-9.3.2) |
| `MAX_SEM_NODES_PER_FRAME` | 65536 | semantiska noder per frame (SPEC-9.3.2) |
| `MAX_FRAME_TEXT_BYTES` | 16777216 | text i träd och display list per frame (SPEC-9.3.2) |
| `MAX_LINKS_PER_FRAME` | 4096 | länkar per frame (SPEC-9.3.2) |
| `fit::MAX` | 2 | högsta `fit` (SPEC-5.2.3) |
| `cap::MAX` | 6 | högsta capability-id (SPEC-A.4.1) |
| `level::MAX` | 3 | högsta `log.level`; högre klampas hit (SPEC-5.2.1) |
| `method::MAX` | 3 | högsta `fetch_begin.method` (SPEC-5.2.7) |
| `button::MAX` | 5 | högsta pekarknapp (SPEC-A.2.2) |
| `weight::MAX` | 1000 | tyngsta `text_style.weight`; `weight::MIN` är 1 (SPEC-5.2.5) |


# Del 4: ABI 1.1: sprites och 3D-lagret

## Vy ABI 1.1 – tillägg till 1.0

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.1`; testet \
`spec_d_1_2_abi_1_1_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` gäller oförändrat; det här är det 1.1 lägger till, \
och varje signatur, nummer, fält, gräns och tal här ändras aldrig inom 1.x (SPEC-D.1.2). \
Normativ text står i `SPEC.md` bilaga D; detta är registret.

- ABI-version: 1.1 (`abi_version()` returnerar 101; `vy_init` får `abi_minor` 1).

### Importer (5)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list (SPEC-D.2.1) |
| 34 | `m3_model(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.1) |
| 35 | `m3_drop(model: i32) -> i32` | `(i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.2) |
| 36 | `dl_scene(ptr: i32) -> i32` | `(i32) -> i32` | display list, 3D-lagret (SPEC-D.5.3) |
| 37 | `dl_mesh(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | display list, 3D-lagret (SPEC-D.5.4) |

### Display list-opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x09 | `SPRITE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; flags: u8 | 28 |
| 0x0A | `SCENE` | view[12], focal, cx, cy, near, far, sun_dir[3], sun[3], sky[3], ground[3], fog[3], fog_start, fog_full, fog_most, shadow_c[3], shadow_r, shadow_reach, clear[3]: f32 | 173 |
| 0x0B | `MESH` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8 | 72 |

### Argumentvärden

| Argument | Värde | Betydelse |
| --- | --- | --- |
| `dl_sprite.flags` | 1 | spegla vågrätt (SPEC-D.3.3) |
| `dl_sprite.flags` | 2 | spegla lodrätt (SPEC-D.3.3) |
| `dl_mesh.flags` | 1 | `olyst`: utan ljus och skugga (SPEC-D.7.4) |
| `dl_mesh.flags` | 2 | kastar skugga (SPEC-D.7.5) |
| `dl_mesh.flags` | 4 | tar emot skugga (SPEC-D.7.5) |

### Det sidan lägger i minnet

| Läses av | Fält, little-endian | Byte |
| --- | --- | --- |
| `m3_model` (SPEC-D.5.1) | n: u32; k: u32; n × hörn; k × index: u16 | 8 + 36·n + 2·k |
| ett hörn (SPEC-D.5.1) | x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8 | 36 |
| `dl_scene` (SPEC-D.5.3) | fälten i `SCENE` efter opkoden | 172 |
| `dl_mesh` (SPEC-D.5.4) | m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32 | 72 |

### Gränser (`vy_abi::m3`, `vy_abi::sprite`)

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| `MODEL_HEADER_BYTES` | 8 | en modells huvud: `n`, `k` (SPEC-D.5.1) |
| `VERTEX_BYTES` | 36 | ett hörn (SPEC-D.5.1) |
| `MAX_VERTICES` | 65536 | hörn i en modell (SPEC-D.5.1) |
| `MAX_INDICES` | 3000000 | index i en modell (SPEC-D.5.1) |
| `MAX_MODEL_BYTES` | 8359304 | största `len` till `m3_model` (SPEC-D.5.1) |
| `MAX_MAGNITUDE` | 1048576 | största belopp av ett läge, en normal, en bildkoordinat, ett matristal eller ett scenvärde: 2^20 (SPEC-D.5.1, SPEC-D.5.4, SPEC-D.6.1) |
| `LAST_MODEL_ID` | 2147483647 | det sista id `m3_model` ger: 2^31 − 1 (SPEC-D.5.1) |
| `MAX_MODELS` | 4096 | levande modeller i en instans (SPEC-D.4.4) |
| `MAX_MODELS_BYTES` | 67108864 | byte av levande modeller i en instans (SPEC-D.4.4) |
| `MAX_MESHES` | 4096 | `MESH` i en lista (SPEC-D.4.3) |
| `MAX_TRIANGLES` | 1000000 | trianglar i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3) |
| `MAX_LIST_VERTICES` | 1000000 | hörn i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3) |
| `SCENE_ARG_BYTES` | 172 | byte `dl_scene` läser (SPEC-D.5.3) |
| `MESH_ARG_BYTES` | 72 | byte `dl_mesh` läser (SPEC-D.5.4) |
| `MAX_IMAGE_SIDE` | 1024 | största sida av en bild på en `MESH` (SPEC-D.5.4) |
| `MAX_COLOUR` | 2 | största kanal i `tint`, `sun`, `sky`, `ground` och `fog`; `clear`, `gloss` och `fog_most` är högst 1 (SPEC-D.5.4, SPEC-D.6.1) |
| `MIN_NEAR, MIN_SHADOW_SIZE` | 9.536743e-7 | minsta `near`, `shadow_r` och `shadow_reach`: 2^-20 (SPEC-D.6.1) |
| `sprite::MAX_MAGNITUDE` | 16777216 | största belopp av `x`, `y`, `w` och `h` i en `SPRITE` som ritas: 2^24 (SPEC-D.3.4) |
| `sprite::MAX_EDGE` | 2147483648 | största belopp av en kant i fysiska pixlar i en `SPRITE` som ritas: 2^31 (SPEC-D.3.4) |

### Ritreglernas tal (`vy_abi::m3`, SPEC-D.7)

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| `SAMPLES` | (6, 14), (14, 10), (2, 6), (10, 2) | en pixels fyra prover, i sextondels pixlar från övre vänstra hörnet (SPEC-D.7.2) |
| `GLOSS_EXPONENT` | 8 + 120 · gloss | blänkets exponent (SPEC-D.7.4) |
| `SHADOW_MAP_SIDE` | 2048 | skuggkartans sida i texlar (SPEC-D.7.5) |
| `SHADOW_OFFSET` | 2.8 | punkten flyttas så många `shadow_r / SHADOW_MAP_SIDE` längs normalen (SPEC-D.7.5) |
| `SHADOW_MARGIN_DIVISOR` | 1000 | en texel skuggar en punkt som ligger mer än `shadow_reach` delat med talet bakom den (SPEC-D.7.5) |
| `SHADOW_TAPS` | 3 × 3 | texlarna kring punkten som skuggan är andelen av (SPEC-D.7.5) |


# Del 5: ABI 1.2: muslåsningen

## Vy ABI 1.2 – tillägg till 1.1

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.2`; testet \
`spec_e_1_2_abi_1_2_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` och `docs/ABI-1.1.md` gäller oförändrat; det här \
är det 1.2 lägger till, och varje signatur, nummer och värde här ändras aldrig inom 1.x \
(SPEC-E.1.2). Normativ text står i `SPEC.md` bilaga E; detta är registret.

- ABI-version: 1.2 (`abi_version()` returnerar 102; `vy_init` får `abi_minor` 2).

### Importer (1)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 38 | `pointer_lock(on: i32) -> i32` | `(i32) -> i32` | muslåsning (SPEC-E.2.1) |

### Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 11 | `POINTER_LOCK` | 1 låst / 0 släppt | varför den släpptes | - | - |
| 12 | `POINTER_DELTA` | dx × 100 | dy × 100 | knappar | modifierare |

### Argumentvärden

| Argument | Värde | Betydelse |
| --- | --- | --- |
| `pointer_lock.on` | 1 | be om lås (SPEC-E.2.1) |
| `pointer_lock.on` | 0 | släpp låset (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 0 | sidan släppte låset, eller bad om det och släppte det igen innan det gavs (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 1 | användaren släppte det med Escape (SPEC-E.2.4) |
| `POINTER_LOCK.b` | 2 | klienten tog tillbaka musen: fönstret tappade fokus, fliken doldes eller byttes, eller klienten frågar användaren om något (SPEC-E.2.4) |
| `POINTER_LOCK.b` | 3 | låset kan inte ges nu (SPEC-E.2.2) |
| `POINTER_LOCK.b` | 4 | låset kan inte ges i den här klienten (SPEC-E.2.2) |

### Gränser

| Konstant | Värde | Betydelse |
| --- | --- | --- |
| tryckets fönster | 1000 ms | ett `POINTER_DOWN`, eller ett `KEY_DOWN` som inte är en upprepning, så här nära ger lås (SPEC-E.2.1) |
| `POINTER_DELTA` per frame | 1 | summan av rörelsen, omedelbart före nästa `vy_frame` (SPEC-E.2.3) |


# Del 6: ABI 1.3: ljud

## Vy ABI 1.3 – tillägg till 1.2

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.3`; testet \
`spec_f_1_2_abi_1_3_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md`, `docs/ABI-1.1.md` och `docs/ABI-1.2.md` gäller \
oförändrat; det här är det 1.3 lägger till. ABI 1.3 är fryst sedan v0.6.0 \
(SPEC-F.1.2). Normativ text står i `SPEC.md` bilaga F; detta är registret.

- ABI-version: 1.3 (`abi_version()` returnerar 103; `vy_init` får `abi_minor` 3).

### Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 39 | `snd_sample(ptr: i32, len: i32, rate: i32) -> i32` | `(i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |
| 40 | `snd_drop(sound: i32) -> i32` | `(i32) -> i32` | ljud (SPEC-F.2.1) |
| 41 | `snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| ett ljuds längd | 2–4194304 byte, jämnt antal | SPEC-F.2.2 |
| ett ljuds takt | 8000–48000 prover/s | SPEC-F.2.2 |
| levande ljud per instans | 256 | SPEC-F.2.2 |
| ljudens längd tillsammans | 16777216 byte | SPEC-F.2.2 |
| `snd_play.left`, `snd_play.right` | 0–1000 tusendelar | SPEC-F.2.4 |
| `snd_play.pitch` | 250–4000 tusendelar | SPEC-F.2.4 |
| spelningar per frame | 64 | SPEC-F.2.4 |
| spelningar som ljuder samtidigt | 32 | SPEC-F.2.6 |


# Del 7: ABI 1.4: identitet

## Vy ABI 1.4 – tillägg till 1.3

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.4`; testet \
`spec_g_1_2_abi_1_4_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.3.md` gäller oförändrat; det \
här är det 1.4 lägger till. ABI 1.4 är fryst sedan v0.7.0 (SPEC-G.1.2). Normativ \
text står i `SPEC.md` bilaga G; detta är registret.

- ABI-version: 1.4 (`abi_version()` returnerar 104; `vy_init` får `abi_minor` 4).

### Importer (1)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 42 | `id_sign(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | identitet, capability `identity` (SPEC-G.2.2) |

### Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 21 | `ID_SIGNED` | begärans id | 0, eller en felkod | ptr | len |

### Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 7 | `identity` |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| frågans längd (`id_sign.len`) | 1–1024 byte | SPEC-G.2.2 |
| begäranden som väntar på svar | 1 | SPEC-G.2.2 |
| begäranden per minut | 30 | SPEC-G.2.2 |
| tryckets fönster när klienten behöver fråga | 1000 ms | SPEC-G.2.2 |
| intygets fyra första byte | `VYA1` | SPEC-G.2.4 |


# Del 8: ABI 1.5: ljus, glas och linjärt ljus

## Vy ABI 1.5 – tillägg till 1.4

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.5`; testet \
`spec_h_1_2_abi_1_5_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.4.md` gäller oförändrat; det \
här är det 1.5 lägger till. ABI 1.5 är fryst sedan v0.8.0 (SPEC-H.1.2). Normativ \
text står i `SPEC.md` bilaga H; detta är registret.

- ABI-version: 1.5 (`abi_version()` returnerar 105; `vy_init` får `abi_minor` 5).

### Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 43 | `dl_look(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret i linjärt ljus (SPEC-H.2.2) |
| 44 | `dl_light(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, punktljus (SPEC-H.2.3) |
| 45 | `dl_glass(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, glas (SPEC-H.2.4) |

### Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x0C | `LOOK` | exposure, bloom, bloom_from, haze: f32 | 17 |
| 0x0D | `LIGHT` | at[3], color[3], reach: f32 | 29 |
| 0x0E | `GLASS` | model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32; flags: u8 | 76 |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `LIGHT` i en lista | högst 16 | SPEC-H.2.1 |
| `MESH` och `GLASS` i en lista | högst 4096 tillsammans | SPEC-H.2.1 |
| vad `dl_look`, `dl_light` och `dl_glass` läser | 16, 28 och 76 byte | SPEC-H.2.2–H.2.4 |
| `dl_glass` läser | m[12]: f32; image: i32; tint[3], gloss, opacity: f32; flags: i32 | SPEC-H.2.4 |
| `exposure` | 2^-20–64 | SPEC-H.2.2 |
| `bloom`, `bloom_from`, `haze` | 0–1, 0–64, 0–4 | SPEC-H.2.2 |
| ljusets `reach` | minst 2^-20 | SPEC-H.2.3 |
| ljusets `color` och glasets `tint`, per kanal | 0–64 | SPEC-H.2.3, SPEC-H.2.4 |
| `GLASS`:s `flags` | bit 0 olyst (1), bit 1 adderande (2), bit 2 tar emot skugga (4) | SPEC-H.2.5 |
| glödens storlekar och vikter | 5, (1, 4, 6, 4, 1) / 16 | SPEC-H.3.4 |


# Del 9: Rum för flera spelare

## Multiplayer: rum och en motor utan tick

**Status:** byggt som ett första steg, och rummen är inte normativa. Arena i förstaperson kräver
muslåsningen (ABI 1.2, `SPEC.md` bilaga E, fryst sedan v0.5.0) och sedan den fick ljud ABI 1.3
(bilaga F, fryst sedan v0.6.0); Vy 0.6.0 eller senare spelar den. Rummen finns i
`crates/vy-room` och `vy-serve`, reglerna och sidan i `modules/arena`, hotanalysen i
`docs/reviews/hotanalys-rum.md` och byggagentens noteringar i `docs/notes/multiplayer.md`. Vad som
ska bli normativ text avgör ägaren när han har spelat (sist på sidan).

Ägaren bad den 5 december 2026 om multiplayer först: all beräkning på servern, en motor utan tick,
och ett arenaspel i 3D för 2–10 spelare på en server med flera rundor per match. Samma dag sa han
ja till att ABI 1.2 byggs ("Men bygg abi 1.2 också då!").

### Läget före

- En sidas modul körs hos spelaren, i flikens sandbox. Servern lämnade ut signerade paket och
  räknade ingenting.
- En sida når nätet bara genom `fetch_begin` (SPEC-5.2.7): en fråga och ett svar, och hela svaret
  buffras innan sidan får det. Det finns ingen kanal där servern skickar själv.
- Klienten v0.4.0 gör en fliks anrop ett i taget, i den ordning sidan ställde dem
  (`crates/vy-shell/src/page.rs`, `spawn_request_worker`). En fråga som servern håller kvar
  spärrar alltså nästa.
- Det finns ingen muslåsning och ingen relativ musrörelse: pekaren kommer som en plats i fönstret.
  Förstaperson med fri mus går inte.
- En sida får inte veta sin egen adress, och `net` gäller de origins manifestet räknar upp
  (SPEC-5.2.8).

### Vad som är byggt

1. **Rum.** `vy-serve` ger en sida rum när `<namn>.room.wasm` ligger bredvid `<namn>.vyp`.
   Servern håller rummen i minnet och lämnar ut dem under `/_vy/room/<namn>/`. `vy-dev build` bygger
   regelmodulen i projektets `room/` och lägger den där, och `vy-dev serve` har samma rum medan man bygger.
2. **Regelmodul.** Spelets regler är en egen WebAssembly-modul utan en enda import. Servern kör
   den instängd, med bränsle och minnestak. Servern har inget spel inbyggt: nästa spel är en ny
   regelmodul bredvid sitt paket, inte en ny server.
3. **Utan tick.** Servern anropar regelmodulen bara när en spelare frågar, och skickar med vad
   klockan är. Reglerna räknar då fram exakt vad som har hänt sedan sist. Ingen tråd, ingen
   timer: ett rum som ingen frågar om kostar ingenting.
4. **Fråga och svar.** Sidan skickar vad spelaren vill och får rummets läge i samma anrop, ett
   anrop i taget, så ofta svaren hinner komma och som mest ett per frame. Det är vad v0.4.0 kan.
   Läget beskriver rörelse, inte platser: "härifrån, så här fort, från den här tidpunkten". Sidan
   ritar mellan svaren utan att gissa.
5. **Sajtens origin i sidan.** `vy-publish build --origin` skriver sajtens origin i sidans modul
   och gör den till manifestets enda `net`-origin, som en klient som litar på sidan beviljar utan
   att fråga (SPEC-8.2.3).

### Regelmodulen

En regelmodul är WebAssembly core utan importer, med minnet exporterat som `memory` och de här
funktionerna, och inga andra; de två sista får saknas. `now` är millisekunder sedan rummet öppnades, och varje anrop har
ett `now` som inte är mindre än det förra.

| Export | Betydelse |
| --- | --- |
| `room_abi() -> i32` | kontraktets version, 1 |
| `room_alloc(len: i32) -> i32` | en buffert i modulens minne som värden skriver en fråga i, eller 0 |
| `room_open(seed: i64)` | rummet öppnas; `seed` är rummets enda slump, från serverns slumpkälla |
| `room_join(now: i64, ptr: i32, len: i32) -> i32` | en spelare kommer in; svaret är spelarens plats (0–255) eller negativt när rummet är fullt |
| `room_leave(now: i64, slot: i32)` | spelaren på platsen lämnar |
| `room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64` | spelarens fråga (dess byte är spelets egna); svaret är `ptr << 32 \| len` till det spelaren ska få |
| `room_info(now: i64) -> i64` | får saknas: vad rummet är nu, i spelets egna byte, för listan av rum (`list`); svaret är `ptr << 32 \| len`, högst 32 byte (`vy_room::MAX_INFO`). Arena räknar inte rummet vidare för den, så en lista kostar nästan inget |
| `room_who(now: i64, slot: i32, ptr: i32, len: i32)` | får saknas: vem spelaren på platsen är, när servern har kontrollerat det: kontots nummer (16 byte) och efter det namnet (UTF-8). En gång för varje plats, efter `room_join` |

Ett nytt spel skriver inte de här funktionerna själv: `vy_rules::room!(spelets regler, antal platser)` gör alla åtta, och
`vy_sdk::table::Table` är sidans halva (guiden, "Ensam eller flera vid samma bord").

Utan importer kan modulen inte nå klocka, slump, nät, disk eller någon annan sida. Allt den vet
kommer genom anropen. Samma följd av anrop ger därför samma svar, byte för byte, på vilken server
som helst (princip 5). Testet `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes`
håller Arenas modul, körd av värden, mot reglerna körda direkt.

### Protokollet mellan sida och server

Sex anrop, alla `POST` med binär kropp, under `/_vy/room/<namn>/`:

| Väg | Kropp | Svar |
| --- | --- | --- |
| `join` | rumskodens längd (med biten `0x80`, `vy_room::LISTED`, när rummet får räknas), rumskoden (0–8 bokstäver och siffror; ingen = fullaste öppna rum med plats, eller ett nytt) och det spelet vill veta om spelaren | biljett (16 byte), plats, rumskodens längd, rumskoden |
| `sync` | biljett och spelets fråga | spelets svar |
| `leave` | biljett | tomt |
| `count` | antalet rumskoder (högst 32), och för varje dess längd och koden | en byte per kod: hur många spelare rummet har, 0 för en kod inget rum har |
| `list` | tom | antalet rum (högst 64, `vy_room::MAX_LIST`), och för varje rumskodens längd och koden, hur många spelare det har, och längden och byten av det `room_info` säger om det (inget när modulen saknar den) |
| `who` | biljett, en nonce från `/_vy/id/nonce` (88 byte) och klientens intyg över den | tomt |

`count` räknar bara rum som får räknas, och `list` tar bara upp dem: ett rum vars första spelare satte biten `0x80` i kodens
längd, och de rum servern ger den som ber om vilket som helst. En sida sätter biten för de rum den
öppnar för vem som helst, och för ett eget rum bara när den som skapar det har bett om det (i Arena
rutan "Visa rummet i listan", Arena 14). Ett annat eget rum bakom en kod får aldrig biten och syns
inte, inte heller för den som nämner varje kod (granskning 0064, fynd 1); att en annan sätter biten
när rummet redan finns ändrar ingenting.

Biljetten är slump från servern och står i kroppen, aldrig i adressen. `404` är en sida utan rum,
`400` en kropp som inte är en begäran eller är längre än spelet tar emot, `410` en biljett som inte
gäller längre (sidan ber då om ett nytt rum), `503` fullt, `429` för många frågor och `500` ett
rum vars modul föll. En kropp får vara högst 537 byte och ska ha sin längd uppgiven: en längre
får `413`, en utan längd `411`, en som väntar på klartecken (`Expect`) `417` och en begäran med
`Connection: upgrade` `400`. Servern läser aldrig en kropp som inte redan är mottagen i sin
helhet (högst 1 024 byte); allt annat avvisas oläst. `GET /_vy/room/<namn>` säger i klartext hur många rum och spelare servern har, hur många
begäranden den har svarat på och vilken adress sidan är signerad att nå, eller varför sidans
regelmodul avvisades. En fråga som får svar skrivs inte i serverns logg.

Gränserna står i hotanalysen: 64 rum, 16 spelare i ett rum, 120 frågor i sekunden per spelare,
tio sekunders tystnad innan en spelare räknas som borta, 100 miljoner bränsle per anrop.

### Vem en spelare är

Ett spel som sparar något åt sina spelare, visar deras namn eller stänger av någon behöver veta vem som
sitter på platsen. Det sidan själv säger i `join` duger inte till det. `who` låter servern ta reda på det,
med samma Vy-ID som spelaren redan är inloggad med:

1. Sidan går in som vanligt med `join` och får sin biljett. En gäst spelar vidare utan namn.
2. Sidan hämtar en nonce: `POST /_vy/id/nonce` med kroppen `1`. Svaret är versionen (en byte) och noncen
   (88 byte).
3. Sidan ber klienten intyga den: `vy_sdk::id::sign(nonce)`, med capabilityn `identity`. Klienten frågar
   användaren den första gången. Intyget kommer som händelsen `IdSigned`.
4. Sidan skickar `biljett + nonce + intyg` till `/_vy/room/<namn>/who`.

Servern kontrollerar intyget (det gäller bara den här sajten, och noncen en gång) och säger det till regelmodulen
genom `room_who`. Kontots nummer är detsamma varje gång, i programmet och i webbläsaren, även om namnet byts:
spara under numret, visa namnet. En plats får ett namn en gång. Att samma konto redan sitter på en annan plats
är spelets sak att se. Svaren är de andra anropens, och dessutom `403` för ett intyg som inte håller och `404`
när regelmodulen inte har `room_who` eller servern inte tar emot några konton.

En regelmodul läses när servern startar. Byts ett pakets regler ska servern startas om; annars
kör den de gamla reglerna mot den nya sidan.

### Utan tick: hur reglerna räknar

Tiden är hela millisekunder. Reglerna är skrivna som om världen stegades en millisekund i taget:
varje figur tar sitt steg, ringen ser vem som är utanför, varje skott tar sitt steg och träffar
eller tar slut, den som inte har någon kraft kvar är ute, den som håller i avtryckaren skjuter,
fasen går vidare och bottarna bestämmer sig. Det är definitionen (`State::tick`).

Motorn stegar inte. Mellan två händelser rör sig allt rätlinjigt, så motorn räknar ut den första
millisekund där något kan ändras: en figur når en vägg eller släpper den, ett skott når en figur,
en vägg eller sitt längsta håll, en figur går över ringens kant, någons kraft tar slut, en fas är
över. Dit hoppar den (`State::advance`), kör det enda ticket och räknar nästa. Allt är heltal
(64 000 enheter på en meter, ett helt antal enheter per millisekund), så var något är efter `k`
steg är `a + k · s` exakt, och "första steget där …" har ett enda svar.

Sedan banorna fick höjd rör sig en figur inte längre rätlinjigt mellan två knapptryck: den går
uppför en trappa ett steg i taget, hoppar, faller och duckar under saker. Definitionen är fortfarande
ett steg per millisekund (`Ground::step`): figuren flyttas längs golvet, kliver upp på det som är
högst 30 centimeter högre, och faller med en fart som ändras var femtionde millisekund, så att allt
förblir heltal. Motorn letar i stället efter en sträcka av likadana steg (`Ground::run`): hur många
millisekunder framåt samma förflyttning gäller innan något ändras (en kant, en vägg, ett tak, golvet
under ett fall, nästa ändring av fallfarten). Ett egenskapstest håller sträckorna mot stegen bland
slumpade lådor, trappor och tak, 1 500 omgångar i varje körning.

Testerna som bär påståendet: motorn och definitionen får samma slumpade knapptryck och ska ha
samma läge i varje jämförd millisekund, fält för fält, genom hela matcher med bottar
(`the_engine_and_the_definition_agree_…`). Varje sökning framåt hålls dessutom mot att ta stegen
ett i taget, också bland slumpade väggar som rör vid varandra. Granskaren av PR #47 skrev egna
tester som gick längre för spelet som det var då, med skott som flög och en ring som krympte:
varje millisekund som motorn hoppade över kördes med definitionen och skulle inte ändra något. De
testerna lämnade repot när Arena blev ett spel i förstaperson (commit 4c50762); det de prövade
som finns kvar, sökningen framåt mot stegen, bärs i dag av egenskapstestet ovan.

Granskaren av PR #50 skrev en ny `review.rs` för världen med höjd
(`docs/reviews/0050-arena-hojd.md`). Den håller sträckorna mot stegen på de tre banorna som de
spelas och bland lådor vars höjder ligger precis på gränsen för vad en figur ryms under eller kliver
upp på, och den håller ett helt rum mot en skugga av varje figur som bara tar ett steg per
millisekund, också när en förflyttning når bakåt i tiden. Tre fel som granskaren planterade i
rummets regler (ett hopp i frysfasen, ett hopp av en utslagen, en förflyttning som når förbi det
rummet redan har avgjort) gick igenom författarens tester och fångas av dem. Det granskningen fann
(en gård som syntes från ett hopp, en bot som gick fram och tillbaka vid en trappa, och ett minne
som gick att tränga undan) är rättat, och proven som visade det är gröna.

Vad det kostar: en sekund av ett rum med tio figurer mitt i en runda kostar omkring 1,6 miljoner
bränsle, under en millisekund av en processorkärna (hela taket på 100 miljoner tog granskaren 19
millisekunder). Ett rum där alla står still kostar en händelse var trettionde sekund.

### ABI 1.2

ABI 1.2 är muslåsningen (`SPEC.md` bilaga E, `docs/reviews/hotanalys-muslasning.md`): pekaren
hålls kvar och sidan får musens rörelse, så att man kan se sig om. Den kräver ingen capability:
ett tryck, Escape och klientens rad i adressfältet är vad som skyddar användaren. Den fungerar
därför också i begränsat läge, som Arena på den publika servern. ABI 1.2 är fryst sedan v0.5.0,
den första klient som har den.

Kanalen där servern skickar själv (`docs/reviews/hotanalys-kanal.md`) kom inte med: spelet
fungerar med frågor, och kanalen får vänta till en senare version.


# Del 10: Vy-ID

## Vy-ID: vem som sitter vid klienten

Du loggar in en gång, i Vy-klienten. Sedan kan varje Vy-sida du säger ja till få veta vem du är, och
sidans server kan kontrollera det själv. Förebilden är en kryptoplånbok: klienten håller en hemlig
nyckel åt dig, och en sida får aldrig se den.

Det här dokumentet beskriver hela tanken och vad som är byggt. Hoten och testerna som håller dem
borta står i `docs/reviews/hotanalys-identitet.md`.

### Läget

| Steg | Vad | Läge |
| --- | --- | --- |
| 1 | Konton, nycklar och ID-tjänsten på servern (`crates/vy-id`, `/_vy/id/` i `vy-serve`, `vy-cli id`) | **byggt** |
| 2 | Att en sida får fråga vem du är (ABI 1.4, SPEC bilaga G): importen, SDK:t, manifestet, den huvudlösa klienten och referenssidan `modules/intyg` | **byggt, fryst** (släpps med v0.7.0) |
| 2 | Inloggningen i klienten med fönster, och frågan till dig i klientens egen yta | **byggt** |
| 2 | Att en sidas server prövar intyget och sparar något under kontot: `/_vy/keep/` i `vy-serve`, och Arenas inställningar och tangenter där | **byggt** |
| 2 | Att rummen vet vem en spelare är | nästa |
| 3 | Säkrare inloggning än lösenord, till exempel BankID, och att godkänna en åtgärd i klientens egen ruta | senare |

Steg 1 ändrar ingenting i klienten eller ABI:t. Steg 2 gör det, och är delat i två: först det en
sida ser (`id_sign`, byggt och prövat utan fönster), sedan det du ser (inloggningen och frågan).
Ägaren sade ja till att frysa bilaga G den 10 december (`docs/notes/frysning-1.4.md`); den första
klient som släpps med den är v0.7.0.

### I klienten

- **Knappen "Vy-ID"** står till höger om adressfältet. Den säger "logga in" eller vem som är
  inloggad. Ett klick öppnar inloggningen överst i fönstret, där flikarna och adressen annars
  står: ID-tjänst, namn, lösenord, "Logga in" och "Skapa konto"; eller vem du är och
  "Logga ut".
- **När en sida frågar vem du är** blir klientens egen rad, den där adressen står, gul och ställer
  frågan. Där kan ingen sida rita, och där står allt Vy frågar dig: en fråga som står någon
  annanstans är inte Vys. Frågan säger vilken sajt som frågar. Ett namn som är för långt visas med sitt slut, från en punkt i
  namnet: `….annan.test`. Är du inloggad säger frågan vad sajten får veta: ditt namn, ditt
  kontonummer och din ID-tjänst. Svaren är "Tillåt" och "Neka". Är du inte inloggad är svaren "Logga in" och
  "Nej": du kan alltså säga nej utan att ha något Vy-ID, och sidan ser ingen skillnad. Loggar du
  in får du sedan frågan om just den sidan. Att logga in är inte att säga ja.
- **Ett tryck, en fråga.** Sidan får bara fråga direkt efter att du tryckt i den, och samma tryck
  räcker inte till en fråga till. Ett ja räknas först när frågan har synts en stund (0,7 s). Om
  frågan dyker upp rakt under pekaren måste du dessutom röra pekaren innan ett ja räknas: ett
  klick som var på väg till något annat är inget ja.
  Medan du skriver en adress är frågan undanställd, och den räknas som ny när den kommer
  tillbaka.
- **Ett ja eller nej sparas för sajten.** Ett ja gäller dessutom bara det konto du var inloggad
  med. `identity` i adressfältet lyser när sidan har fått veta vem du är. Ett klick på den tar
  tillbaka det, och sidan får då fråga igen. Har du sagt nej och ångrar dig: klicka på
  `identity`, så ställer klienten frågan igen.
- **Loggar du ut** tas `identity` tillbaka från varje sida, varje ja glöms, och filen med din
  identitet skrivs över och tas bort.
- **Identiteten** ligger i filen `identity` i klientens datakatalog, läsbar bara för dig. Det är
  samma fil som `vy-cli id --file` skriver. **Den som har filen är du**: lösenordet behövs inte
  för att använda den.
- **Inloggningen öppnas bara från klientens rad:** från frågan där, eller från knappen
  "Vy-ID". Den tar då hela klientens övre del, där flikarna och adressen annars står: ID-tjänst,
  namn och lösenord i en rad, med knapparna ovanför. **Lösenordet skrivs bara där.** Ingen sida
  kan rita där, så ett lösenordsfält nere i en sida är aldrig Vys.
- **Lösenordet** sparas aldrig. Medan inloggningen är öppen får ingen sida några tangenter
  eller klick: stäng den ("Avbryt" eller Esc) för att komma tillbaka till sidan.
- **ID-tjänsten** som står ifylld är den du själv valde förra gången, och annars VyberWebs egen,
  www.vyber.se, dit startsidans rutor leder. Aldrig sajten du råkar titta på. Tjänsten står först
  i rutan, och du kan skriva en annan.

### Tanken på en minut

Tre parter:

- **Klienten** håller din identitet: en nyckel som bara finns hos dig. Med den signerar klienten ett
  intyg varje gång en sida du godkänt frågar vem du är.
- **ID-tjänsten** håller ditt konto: ditt namn, och nyckeln inlåst under ditt lösenord, så att du kan
  logga in från en annan dator. Tjänsten går också i god för att nyckeln hör till kontot, med ett
  certifikat som den signerar. Tjänsten ser aldrig ditt lösenord och kan inte låsa upp nyckeln.
- **Sidans server** vill veta vem du är. Den skickar en slumpad fråga, får tillbaka ett intyg och
  kontrollerar två signaturer. Den behöver ingen hemlighet och ringer ingen.

Ingen sida ser lösenordet eller nyckeln. Ett intyg gäller bara för den sajt och den fråga det
gjordes för, så det går inte att ta med sig till en annan sajt eller använda en gång till.

### Var räknas saker?

I Vy ligger sanningen på servern. Sidan i klienten visar och tar emot tryck.

- **Ett spel som Arena** räknar redan allt på servern (`docs/multiplayer/README.md`). Klienten
  gissar bara lite i förväg för att det ska kännas snabbt, och servern har sista ordet.
- **En bank** gör likadant utan gissningen: sidan skickar "för över 100 kr till X", servern avgör,
  och sidan visar svaret.

Servern behöver inte skicka färdiga bilder. Det räcker att den skickar *vad som ska visas*. Det
viktiga är tre saker: servern litar aldrig på vad en sida påstår, förbindelsen är krypterad (alla
`vy://`-sidor hämtas över HTTPS, SPEC-7.1.3), och servern vet vem den talar med. Det sista är vad
Vy-ID ger. För en bank kommer steg 3 till: du godkänner själva åtgärden i klientens egen ruta, som
sidan inte kan rita över, och klienten signerar just den texten.

### Så går det till

**Skapa konto** (i klienten):

1. Du väljer namn och lösenord.
2. Klienten gör en ny nyckel, din identitet.
3. Klienten räknar fram två saker ur lösenordet med Argon2id, en långsam räkning som gör det dyrt
   att gissa: en inloggningsnyckel och en låsnyckel. Hur tung räkningen ska vara säger tjänsten,
   och den är lika tung för alla konton. Klienten går bara med på en räkning som varken är för
   lätt (då vore lösenordet billigt att gissa) eller orimligt tung.
4. Klienten låser identiteten med låsnyckeln och skickar till tjänsten: namnet, den *publika* halvan
   av inloggningsnyckeln, den *publika* halvan av identiteten och den låsta identiteten.
5. Tjänsten ger kontot ett nummer, som den själv slumpar, och svarar med ett certifikat: "kontot
   heter så här, har det här numret och den här nyckeln", signerat.

**Logga in från en annan dator:**

1. Du skriver namn och lösenord. Klienten frågar tjänsten hur just ditt lösenord ska räknas om.
2. Klienten räknar fram samma två nycklar och bevisar med inloggningsnyckeln att lösenordet var
   rätt, utan att skicka det.
3. Tjänsten lämnar ut den låsta identiteten. Klienten låser upp den med låsnyckeln.

**En sida frågar vem du är** (steg 2):

1. Sidans server hittar på en fråga: slumpade byte som den minns.
2. Klienten frågar dig första gången: "Får sidan veta vem du är?".
3. Klienten signerar sidans adress och frågan med din identitet och lägger till certifikatet. Det är
   intyget.
4. Sidans server kontrollerar att certifikatet är tjänstens, att det inte har gått ut, och att
   identiteten har signerat just den här sajtens adress och just den frågan.

### Vad tjänsten sparar

Per konto: namnet, kontots nummer, hur lösenordet räknas om (ett salt och Argon2id:s tre tal), två
publika nycklar och den låsta identiteten. Det ligger i `accounts.log` i tjänstens katalog, en rad
per konto. Bredvid ligger `issuer.key`, tjänstens egen nyckel, som den signerar certifikat med, och
`lock`, en tom fil som tjänsten håller låst så länge den kör: två tjänster på samma katalog skulle
skriva över varandras konton, så den andra startar inte. `passkeys` håller den publika halvan av
kontonas passnycklar; det finns ingenting i den som loggar in någon.

Den som stjäl **kontofilen** kan inte logga in som någon. Den kan börja gissa lösenord, och varje
gissning kostar då 64 MiB minne och tre varv Argon2id. Därför är ett långt lösenord viktigt: minst
tio tecken krävs, och en fras är bäst.

Den som stjäl **`issuer.key`** kan däremot skriva ett certifikat för vilket namn som helst, och en
sidas server tror på det. Den filen är tjänstens hela trovärdighet. Den ska aldrig in i repot eller
en logg, och den som misstänker att den läckt byter nyckel (det ingår i steg 2).

**Glömt lösenord går inte att återställa i steg 1.** Identiteten är låst under lösenordet och ingen
annan kan öppna den, som i en plånbok. I steg 3 kan ett konto som är knutet till BankID få en ny
nyckel i stället: kontots nummer är detsamma, och det är numret som sidor känner dig på.

### Regler

- **Namn:** 3–20 tecken av `a`–`z`, `0`–`9` och `_`, det första en bokstav. Inga versaler och inga
  tecken utanför dem, så att ett namn har en enda stavning. Tecken som liknar varandra finns kvar
  (`l` och `1`, `o` och `0`, `rn` och `m`): två olika namn kan se lika ut.
- **Lösenord:** minst 10 tecken, och inte samma som namnet. Det är klienten som kontrollerar det:
  tjänsten får aldrig se lösenordet och kan inte veta hur långt det är.
- **Certifikat:** gäller i sju dagar. Klienten förnyar det med identiteten, utan lösenord.
- **Fel lösenord:** fyra försök är fria. Efter det femte måste namnet vänta 30 sekunder, och varje
  nytt fel dubblar väntan, högst en timme. Felen räknas i kontot självt, så ingen kan få dem glömda
  genom att gissa på andra namn. Den som redan är inloggad märker ingenting, för ett certifikat
  förnyas med nyckeln.
- **Ta bort konto:** allt utom namnet och kontots nummer försvinner från tjänsten. Båda förblir
  upptagna, så att ingen annan kan bli du.
- **Adresser:** högst 600 anrop i minuten och 40 nya konton om dygnet från en adress. Ett helt
  IPv6-nät (de första 64 bitarna) räknas som en adress.

### För den som bygger en sidas server

En server behöver en enda funktion och ID-tjänstens publika nyckel:

```rust
let who = vy_id::verify_assertion(
    &assertion,                 // det sidan skickade
    "vy://spel.example",        // serverns egen sajt, aldrig något ur begäran
    &challenge,                 // frågan servern själv gjorde och nu tar en enda gång
    now_in_seconds,
    &[vy_id::Issuer { host: "id.example", key: issuer_key }],
)?;
// who.issuer och who.uid tillsammans är kontot: det servern sparar saker under.
// who.name är namnet att visa.
```

Fyra saker är serverns ansvar: frågan ska vara färsk och slumpad, den ska användas en gång,
adressen ska vara serverns egen och inte tas ur en begäran, och det som sparas om en person ska
sparas under **tjänsten och numret tillsammans**. Numret är bara unikt hos den tjänst som gav det:
en server som litar på två tjänster och sparar under numret ensamt låter ett konto hos den ena bli
ett konto hos den andra.

En tjänst som byter nyckel har två under en tid. Ge då `verify_assertion` båda, med samma värdnamn:
ett certifikat från någon av dem duger.

En sida utan egen server kan låta ID-tjänsten svara, när sidan ligger på samma sajt: `nonce` ger en
fråga och `check` säger vem intyget är från.

### I webbläsaren

En webbläsare loggar in på **en** sida: `/logga-in` på sajten som har kontona. `/konto` på samma sajt
visar vad kontot har. Webbvisningens knapp "Logga in" går dit och kommer tillbaka till sidan man var på.
Inget lösenord till Vy-ID skrivs någonsin i en webbläsare. Det finns två vägar in (SPEC-7.2.11):

- **En passnyckel**: ansiktet, fingret eller kodlåset. Den som är ny väljer ett namn och får en på ett par
  sekunder, utan e-post och utan VyberWeb. Nyckeln ligger i telefonen eller datorn och fungerar bara på den
  sajtens adress, så den går inte att lura av någon på en sida som ser likadan ut.
- **En kod som godkänns i VyberWeb**, på sidan `koppla`, för den som redan har ett konto där. Kontot kan
  sedan få en passnyckel på `/konto`.

Det som passnyckeln öppnar är webbläsaren, inte identiteten: webbläsaren har en egen nyckel som inte går
att läsa ut, och får ett certifikat för ett dygn i taget i högst 30 dagar.

**I programmet VyberWeb** tas ett sådant konto in med en kod (SPEC-7.2.14): `/konto` visar `ada_l+K7QM2RTX`,
som skrivs som namn i VyberWeb, och där väljer man ett lösenord. Kontot är detsamma och har sedan båda
vägarna in. Samma väg byter ett lösenord som är glömt eller som någon annan har: kontot får då en ny
identitet, den förra gäller inte, och alla andra webbläsare loggas ut. Till det krävs en passnyckel som har
funnits på kontot i ett dygn. Den som har fått en webbläsare godkänd, eller lånar en, kan alltså inte ta kontot.

**Tills dess öppnas ett konto från en webbläsare bara med sina passnycklar.** Försvinner den enda går det inte
att öppna igen. Därför ber `/konto` om en till på en annan enhet. (De flesta telefoner och webbläsare sparar passnyckeln i
användarens konto hos Google, Apple eller Microsoft, så att den följer med till nästa telefon.)

#### En inloggning, alla sajter

En sajt som tar en annan tjänsts konton skickar webbläsaren till tjänstens `/logga-in`. Är man inloggad
där frågar den en gång om sajten ska få veta vem man är; sedan går det av sig självt, och ingen skriver
något (SPEC-7.2.12). Tillbaka följer ett *pass*: tjänstens signatur för den sajten, den webbläsaren och
två minuter. Sajten prövar det själv, med nyckeln den har, och ringer ingen.

**Den som gör en sajt gör ingenting för det.** `vy-dev host`, som sajtmallen använder, tar kontona hos
`www.vyber.se` av sig själv. `VY_ID_TRUST` byter tjänst, och `VY_ID_TRUST=nej` stänger av. Utan volym kan
folk logga in, men sidorna sparar inget åt dem på sajten, och de loggas ut när sajten startar om.

Vad som händer när någon försöker lura det står i `docs/reviews/hotanalys-inloggning.md`.

### Det en sida sparar

En sajt som är en ID-tjänst sparar också lite åt sina sidor under varje konto, så att det följer
kontot från klient till klient: Arena sparar inställningarna och tangenterna där. Klientens egen
lagring (`state_put`) gäller per origin och dator, och en ny klient börjar med den tom.

1. Sidan ber om en fråga: `POST /_vy/id/nonce` (tabellen nedan).
2. Sidan ber klienten signera den (`id::sign`). Första gången på sajten frågar klienten användaren,
   i sin egen rad, och bara direkt efter ett tryck i sidan; Arena ber om det först efter ett tryck i
   sin meny med fri mus, aldrig med trycket som går in i ett rum eller mitt i spelet. Har användaren
   sagt ja signerar klienten sedan utan att fråga, också vid nästa besök. Har användaren sagt nej
   frågar sidan inte igen.
3. `POST /_vy/keep/<sida>/open` med versionen 1, frågan och intyget. Servern prövar intyget med
   sin egen `check` (frågan tas en gång, origin är sajtens egen) och svarar med versionen, en
   biljett på 32 slumpade byte och det som är sparat, med längden i två byte först (little-endian).
   Arena tar upp det servern har, utom det spelaren ändrat i klienten sedan sidan började: det
   behåller sidan, inställning för inställning och tangent för tangent, och sparar det på servern.
4. `POST /_vy/keep/<sida>/save` med versionen, biljetten och högst 991 byte sparar dem i stället
   för det som fanns. Högst en gång i halvsekunden per biljett.
5. Det som är större, högst 32 KiB, skickas i delar: `POST /_vy/keep/<sida>/part` med versionen,
   biljetten, delens nummer från noll, hur många de är (en byte var) och högst 989 byte. Delarna
   kommer i ordning, och den sista sparar helheten. Fram till dess är inget ändrat. Svaren:

   | Status | Vad det betyder | Vad sidan gör |
   | --- | --- | --- |
   | 200 | delen är mottagen; efter den sista är allt sparat | nästa del |
   | 409 | delen följer inte på den förra | börjar om från noll |
   | 412 | en annan biljett för kontot har sparat sedan den här öppnades | öppnar en ny, ser vad som finns och avgör |
   | 413 | för stort | ger upp |
   | 429 | för tätt | väntar en halv sekund |
   | 503, 507 | servern har inte plats just nu, eller inte alls | försöker senare |

   Ett konto har en försändelse i taget, från vilken biljett den än kommer. Den som är på väg får bli
   klar, och en annan får 429 så länge. En som ingen har fortsatt på fem sekunder, eller som tagit en
   halv minut, glöms.

   `save` frågar inte om någon annan har sparat: den sista gäller. Den som sparar noll byte får det
   sparade borttaget.

Det sparade ligger i `keep/<sida>/<kontonummer>` i tjänstens katalog, på Railway alltså på
volymen, en fil per konto och sida (hela block på disken, oftast 4 KiB styck). Bara sidor som sajten själv
har får något sparat. Sidans namn är en plats, inte en vägg: sajtens sidor har samma origin, och ett
intyg en av dem fått öppnar en annan sidas förvaring på samma sajt, som klientens egen lagring också
gäller per origin. En biljett gäller tolv timmar och glöms när servern startar om; sidan öppnar då en
ny, utan att fråga användaren. Ett konto har högst fyra biljetter per sida: en ny tar platsen av den
som går ut först. Tas kontot bort försvinner det sparade och kontots biljetter med det.

Vad som kan gå fel och vad som hindrar det:

- **Någon annan läser eller skriver mitt.** Biljetten fås bara med ett intyg för just den här
  sajten och en färsk fråga från den, och filen väljs av kontonumret i det prövade
  certifikatet, aldrig av något i begäran. Biljetten är slumpad och visas aldrig i en logg.
- **En annan sajt använder mitt intyg.** Intyget gäller sajtens origin och en fråga som bara den
  här tjänsten har gjort, en gång (SPEC-G.2.4).
- **Någon fyller disken.** En fil per konto och sida, högst 32 KiB, och bara sidor som finns.
  Konton kan bara skapas i den takt tjänsten tillåter (tio om dygnet från en adress). Hela sajten
  sparar högst 256 MiB; sedan får ingen ny fil plats, och loggen säger det en gång. De som finns
  kan sparas om så länge de inte kräver fler block.
- **Någon fyller minnet med halva försändelser.** Ett konto har en i taget, bara det som har kommit
  räknas, högst 32 MiB väntar på en gång, och en som stannat i fem sekunder lämnar plats.
- **Två klienter skriver över varandra.** Den som sparar i delar får 412 när en annan har sparat
  sedan den öppnade, och skriver då inget. Från prövningen tills filen är på plats håller servern ett
  lås, så att två som sparar samtidigt aldrig båda får höra att det gick.
- **Ett konto tar alla biljetter.** Högst fyra per konto och sida; en ny tar platsen av kontots
  äldsta (granskning 0083, fynd 4).
- **Någon tar slut på minnet.** Högst 10 000 biljetter på en gång: är de så många glöms de som
  gått ut, och finns ingen sådan den som går ut först.
- **Ett borttaget konto finns kvar.** När tjänsten tagit bort ett konto tar servern bort det sidor
  sparat under det och kontots biljetter (granskning 0083, fynd 3).

### Konton från en annan tjänst

En sajt behöver inte ha egna konton för att spara åt sina besökare. Den kan ta konton från en
ID-tjänst som finns, så att den som har ett Vy-ID på till exempel `www.vyber.se` använder det:

```sh
VY_ID_TRUST="www.vyber.se dac89a93feb5b5965d3e0c5d9629d3b85f88605f68eeb579fdd3ee1c7417f581"
```

Det är raden på tjänstens `/.well-known/vy-id`. Den skrivs in en gång av den som driver sajten och
hämtas aldrig över nätet: annars avgjorde svaret på vägen vem alla är. Variabeln läses av `vy-serve`
(med `--id-dir`) och av `vy-dev host`, som sparar i `vy/id` på volymen (`docs/RAILWAY.md`) och tar
`www.vyber.se` när ingenting är sagt.

Så här blir det:

- **Intygen prövas på sajten.** De är signerade av den andra tjänsten, för den här sajtens adress
  och över en fråga som sajten själv gjorde. Sajten ringer ingen.
- **Kontot får ett annat nummer här**, räknat ur tjänstens värd och numret där tillsammans
  (`vy_id::service::guest_uid`), samma på alla sajter som tar den tjänstens konton. Det är under det
  numret allt sparas.
- **Sajten ger inga konton.** `register`, `login` och de andra svarar 403 och säger var kontona finns.
  `/.well-known/vy-id` svarar 404. Användarnas egna sidor, bygget och Brev kräver egna konton och går
  inte att slå på.
- **Webbläsare loggar in hos tjänsten** och kommer tillbaka med ett pass ("En inloggning, alla sajter").
  Har sajten sidan `koppla` kan en kod också godkännas där från VyberWeb. Webbutfärdarens nyckel gör servern själv i `webb-issuer.key` bredvid det andra,
  om `VY_WEBB_ISSUER_KEY` inte är satt.
- **Antingen eller.** Finns det egna konton i katalogen tar sajten inte en annans: den visas som
  vanligt, är ingen ID-tjänst och säger varför i loggen.
- **Byter sajten tjänst, eller tjänsten nyckel**, slutar alla kopplade webbläsare att gälla. Den som
  har tjänstens gamla nyckel är alltså ingen här när den nya är inskriven.

Två saker är sämre än med egna konton, och de hör ihop: sajten får inte veta om kontot tas bort eller
får ett nytt lösenord hos tjänsten. Ett intyg gäller som längst i certifikatets sju dagar, och en
webbläsare som kopplas den sista av dem i trettio dagar till: trettiosju som mest. Den som vill
avsluta en koppling tidigare trycker "Logga ut" på sajten, eller gör det på dess `koppla`. Det som är sparat ligger kvar tills någon
sparar noll byte; servern städar inte bort det som ingen använder. Hoten står i
`docs/reviews/hotanalys-konton-fran-en-annan-tjanst.md`.

### Tjänsten över HTTP

En `vy-serve` som startas med en katalog för konton (`--id-dir`, `VY_ID_DIR`) är en ID-tjänst. Den
signerar som det värdnamn sajten startades med (`--host-name`), aldrig som ett namn en begäran bar
med sig. Dess publika nyckel står på `/.well-known/vy-id`.

Varje anrop är en `POST` till `/_vy/id/<verb>` med en binär kropp på högst 1 024 byte, som börjar
med versionen 1 (de med passnycklar högst 4 096). Ett svar med annan status än 200 är några ord på engelska.

| Verb | Kropp efter versionen | Svar efter versionen |
| --- | --- | --- |
| `nonce` | – | en fråga att signera över (88 byte som gäller i två minuter, en gång) och vad ett lösenord kostar att räkna om här (tre tal) |
| `params` | namnet | hur lösenordet räknas om: tre tal och ett salt |
| `register` | namn, omräkning (tjänstens egen, annars nekas den), salt, inloggningsnyckel, identitet, låst identitet, nonce, signatur | certifikatet, med numret tjänsten gav kontot |
| `login` | namn, nonce, signatur med inloggningsnyckeln | den låsta identiteten och certifikatet |
| `renew` | kontonummer, nonce, signatur | ett nytt certifikat |
| `password` | kontonummer, omräkning (tjänstens egen), nytt salt, inloggningsnyckel, låst identitet, nonce, signatur | – |
| `delete` | kontonummer, nonce, signatur | – |
| `check` | nonce, intyg | nivå, kontonummer och namn |
| `webb-begin` | webbnyckel, nonce, signatur med webbnyckeln | en kod på åtta tecken (`ABCDEFGHJKLMNPQRSTUVWXYZ23456789`) som gäller fem minuter, en gång |
| `webb-wait` | webbnyckel, koden | `0` medan koden väntar, `1` när den är godkänd; utan nonce och signatur, under en egen gräns på 600 i minuten per adress |
| `webb-cert` | webbnyckel, nonce, signatur med webbnyckeln | `0` medan koden väntar, eller `1` och ett webbcertifikat för ett dygn |
| `webb-end` | webbnyckel, nonce, signatur med webbnyckeln | – |
| `webb-code` | koden, nonce, intyg med identitetens eget certifikat | hur många sekunder sedan koden gjordes (fyra byte), och `1` om den begärdes från samma adress som frågar, annars `0` |
| `webb-approve` | koden, nonce, intyg med identitetens eget certifikat | – |
| `webb-list` | nonce, intyg med identitetens eget certifikat | antal, och för varje webbläsare dess id (8 byte), när den kopplades och när kopplingen tar slut; sist hur många passnycklar kontot har |
| `webb-remove` | webbläsarens id, nonce, intyg med identitetens eget certifikat | – |
| `webb-passkeys` | nonce, intyg med identitetens eget certifikat | – ; alla passnycklar är borttagna och alla webbläsare utloggade |
| `pk-name` | namnet, webbnyckel, nonce, signatur med webbnyckeln | numret kontot får; namnet hålls i fem minuter |
| `pk-register` | namnet, webbnyckel, nonce, signatur, passnyckelns id och publika halva | – ; webbläsaren är kopplad |
| `pk-login` | vilket konto (16 byte), webbnyckel, passnyckelns id, authenticatorData, clientDataJSON, dess signatur, nonce, signatur med webbnyckeln | – ; webbläsaren är kopplad |
| `pk-adding` | vilket konto, webbnyckel, nonce, signatur | – ; `pk-add` därifrån går bra i fem minuter |
| `pk-add` | passnyckelns id och publika halva, vilket konto, webbnyckel, nonce, signatur | – |
| `pk-list` | vilket konto, webbnyckel, nonce, signatur | nivå, om inloggningen är färsk, passnycklarna och de kopplade webbläsarna |
| `pk-remove` | vad (0 passnyckel, 1 webbläsare, 2 alla andra webbläsare), id, vilket konto, webbnyckel, nonce, signatur | – |
| `pk-delete` | vilket konto, webbnyckel, nonce, signatur | kontots nummer |
| `pk-code` | vilket konto, webbnyckel, nonce, signatur | en kod på åtta tecken för programmet, i tio minuter |
| `claim` | som `register`, med koden före noncen, signerad med den nya identiteten | certifikatet |
| `pass` | sajtens värd, koden där, nonce, intyg med webbcertifikatet | passet |
| `pass-in` | webbnyckel, passet; på sajten som tar tjänstens konton | – ; webbläsaren är kopplad där |

"Vilket konto" är numret på det sidan visar, eller nollor för det som är inloggat. Är det ett annat svarar
tjänsten `409` på en passnyckel och `412` på resten, och gör ingenting.

De som börjar med `webb-` hör till webbvisningen (`docs/webb/W4.md`, steg C, SPEC-7.2.7): en webbläsare kopplas
till kontot från VyberWeb, på sajtens sida `koppla`, utan lösenord och utan identitetens nyckel.
På en sajt med kopplingen för assistenter (`docs/bygg/README.md`, steg 3) svarar `vy-serve` själv
`webb-code` och `webb-approve` för en kod som en assistents inloggningssida visar: `webb-code` med
`1` och värden som assistentens token går till och värden kontot publicerar på efter det vanliga
svaret, och `webb-approve` med `1`. En annan kod går till tjänsten som förut.
Webbcertifikaten är `VYC1` som identitetens, men från en egen utfärdare med en egen nyckel och
värden `webb.<värd>`, och ingen annan server känner den: de gäller bara hos tjänsten själv, i
`check` och därmed för `/_vy/keep/`, och aldrig för att koppla, lista eller ta bort en webbläsare.
Ett konto har högst fem kopplade webbläsare (en sjätte tar den äldstas plats), och en koppling gäller 30
dagar från godkännandet.
En adress (en IPv4-adress, eller ett IPv6-nät på 64 bitar) har högst åtta koder som väntar. Ett
nytt lösenord tar bort kontots alla kopplingar, och så gör det att kontot tas bort; en session
under `/_vy/keep/` som en webbläsare öppnade slutar gälla när dess koppling tas bort. Kopplingarna
sparas i `webb-pairings` bredvid kontona; går filen inte att skriva svarar tjänsten 500, och
ingenting är ändrat.

Signaturerna är Ed25519. Varje signerad sak börjar med en egen etikett (`vy_id::tag`), så att en
signatur gjord för ett ändamål aldrig gäller för ett annat. Varje begäran till tjänsten har
dessutom tjänstens värdnamn under signaturen, och ett certifikat har det i sig, så att det som
gjorts för en tjänst inte gäller hos en annan.

Bakom en proxy räknas den som frågar efter adressen i `X-Real-IP`. En begäran med två sådana huvuden
har ett som någon annan än proxyn skrev: då tros ingen av dem, och den som frågar delar gräns med
dem som saknar adress.
Exakt vilka byte som står var finns i `crates/vy-id/src/service.rs` och `client.rs`.

### Prova utan fönster

```sh
vy-serve --dir site --id-dir id-data &                 # en tjänst på localhost:8080
vy-cli id register localhost:8080 ada --file ada.id    # lösenordet läses från tangentbordet
vy-cli id who --file ada.id
vy-cli id check --file ada.id                          # tjänsten säger vem filen är
vy-cli id login localhost:8080 ada --file annan-dator.id
```

Filen som `--file` pekar ut **är** identiteten: den som läser den är kontot.

### En sida frågar: så ser det ut i koden

Sidans manifest begär `identity` och anger `"abi": "1.4"`. I sidan:

```rust
use vy_sdk::id;

// I hanteraren för ett klick: frågan kom från sidans server.
let request = id::sign(&question)?;

// Senare, i App::event:
Event::IdSigned { request, assertion: Ok(bytes) } => { /* skicka bytes till servern */ }
Event::IdSigned { request, assertion: Err(why) } => { /* Denied, Net eller Oom */ }
```

På servern prövas intyget med `vy_id::verify_assertion` (avsnittet ovan). Sidan själv kan läsa
vad intyget säger med `id::said`, för att visa ett namn medan servern svarar, men den kan inte
pröva det och ska inte låta det avgöra något.

Utan fönster går hela vägen att köra: ett konformansfall anger vem användaren är och vad den svarar
(`identity = {…}` i `conformance/cases.toml`, SPEC-G.2.8), och `modules/intyg` är en sida som
frågar och visar svaret. Hoten och vad som begränsar dem står i
`docs/reviews/hotanalys-identitet-2.md`.

### Det som inte är byggt än

- Att byta tjänstens nyckel.
- Återställning för den som varken har lösenordet eller en passnyckel. Den som bara har ett lösenord och
  tappar det kommer inte in. En stulen identitet spärras från `/konto`, och det kräver också en passnyckel;
  `vy-cli id password` byter bara lösenordet.
- Att en server litar på flera ID-tjänster går i funktionen ovan, men `vy-serve`s egen `check` litar
  på en: sig själv, eller den i `VY_ID_TRUST`.
- Arena sparar inställningar och tangenter under kontot, men ingen statistik än.


# Del 11: Ett spel från grunden

## Ett spel från grunden

Hur ett spel på Vy byggs, efter de två spel som finns i repot: **Hopp 3D** (`modules/hopp3d`, en
spelare, plattformar i 3D) och **Arena** (`modules/arena`, förstaperson för upp till tio i ett
rum på servern, med bottar). Läs del 2 (SDK:t) och del 4 (3D-lagret) först. Här står hur
delarna sätts ihop till ett spel, vad som är svårt och hur det hålls rätt med tester. Avsnitt 10
tar ett litet spel från en tom katalog till en sida som går, med koden i sin helhet.

Arena och Hopp 3D på `main` kan kräva en ABI som ingen släppt klient kör (se förordet). Läs deras
källor på taggen för din version; ramperna, det som går sönder och minorna i Arena kom efter
v0.8.0. Namnen och filerna nedan är Arenas egna och kan ändras.

### 1. Delarna i ett spel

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

### 2. Tiden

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

### 3. Världen: kroppar, banor och kollision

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

### 4. Ritningen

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

### 5. Styrning och menyer

- **Muslåsning** (del 5). Sidan ber om låset efter ett klick och får sedan musens rörelse som
  skillnader. Escape är klientens och släpper låset. Sidan ska fungera utan lås också, för den
  som inte vill ge det.
- **Tangenter som går att ändra.** Arena har en lista med vad varje tangent gör (`keys.rs`), sparar
  den i sidans lagring och visar den i en flik i menyn. Lägg en ny sak sist i listan, så att en
  sparad lista från förut fortfarande går att läsa.
- **Menyer** byggs med `vy_sdk::ui` och har ett semantiskt träd, så att de går att använda med
  tangentbordet och en skärmläsare (del 2, avsnitt 7).

### 6. Ljud

Ljud byggs in i modulen som QOA med `include_bytes!`, avkodas med `vy_sdk::qoa` och lämnas till
klienten en gång med `snd::sample` (del 2, "Ljud", och del 6). Till och med ABI 1.5 läser inget
anrop en resurs som byte, så där kan ett ljud inte ligga i manifestet. Spelet säger *vad* som hörs och var. Sidan räknar fram styrkan och vänster–höger efter avståndet och riktningen till lyssnaren.
Händelser i världen, som ett skott eller ett steg, blir korta ljud med en plats. Musik spelas i
delar som följer varandra. Arena gör sina ljud med ett skript (`modules/arena/res/make_sounds.py`)
och packar dem i en fil som byggs in i sidan (`modules/arena/res/ljud.vyl`).

#### Ljud i rymden (ABI 1.10)

Med ABI 1.10 ligger ljuden i manifestet som QOA-filer, och `vy_sdk::sound` gör det som annars är
varje spels eget arbete: platser runt huvudet, musik i lager som byter på takten, väggar, rum och
musik som sjunker undan när någon talar (del 2, "Ljud i rymden och musik"). Låt simuleringen säga
*vad* som hände och *var*, och låt ett enda ställe i sidan göra röster av det. Den kollisionsfråga
spelet redan har räcker som `free` åt `behind` och `Room`. Dela upp bussarna från början: världen,
musiken, talet och menyerna, var och en med ett reglage i inställningarna. Exemplet är `modules/ljud`.

### 7. Flera spelare: rum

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

### 8. Tester som håller ett spel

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

### 9. En karta över Arena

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

### 10. Ett nytt spel, steg för steg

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


# Del 12: Grafikmotorn: allt en 3D-scen kan ha

## Grafikmotorn: allt en 3D-scen kan ha

3D-lagret är den del av klienten som ritar en värld: modeller, ljus, skuggor, väder, vatten och det
som lyser. En sida säger i varje bild vad som finns och hur det ska se ut, och klienten ritar det med
grafikkortet. Den här sidan är registret över delarna: vad var och en gör, värden att börja med, och ett
exempel som har allt. Hur man gör ett helt spel av det står i `docs/3d-lager/SPEL.md` (i handboken: del 13), och hur man får in
modeller i `docs/SDK.md` ("Matte, platser, former och figurer").

**Manifestet.** En sida som använder allt det här skriver `"abi": "1.9"` och ber om mer minne än mallens 2 MB:
`"memory_max": 128` är 8 MB, som exempelspelen har (en enhet är 64 KB). `vy-dev build` säger till om versionen är
för låg.

**Vad som är låst.** `scene` och `mesh` finns från ABI 1.1, och `look`, `light` och `glass` från 1.5.
Resten är ABI 1.6 och 1.9. Allt är låst och ändras inte: VyberWeb har det från v0.9.0, och webbvisningen på en
egen sajt har det.

### Delarna, i den ordning de måste komma

Kommer en del för sent vägras den (`DlState`), och resten av bilden uteblir. Allt utom `scene` går att
hoppa över. Det som behöver en `look` i samma bild är `shade`, `grade`, `relief`, `toon`, `focus`, `rim`, `air`,
`matter`, `mirror`, `sheer` och `water`; de andra klarar sig utan. "En per bild" betyder en för varje bild i paketet: delen gäller alla modeller som ritas med
den bilden, så ge saker som ska bete sig olika var sin bild.

| Del | Vad den gör | Börja med | Hur många |
| --- | --- | --- | --- |
| `scene` | ögat, solen, himlens och markens ljus, dimman och den skarpa skuggkartan | se exemplet; `shadow_radius` 12–13 | en, först i listan |
| `mesh` | en modell på en plats, i sin bild och färg | himmel, mark, det en figur håller | se *Taket* nedan |
| `look` | ljus som i verkligheten: det får gå över vitt, glöder (`bloom`) och får en filmisk kurva | `exposure: 1.0`, `bloom: 0.3` från `1.1`, `haze: 0.45` | en |
| `light` | ett punktljus: eld, lyktor, ett slag. Kastar ingen skugga | färg 2–10, `reach` 4–8 | 16 |
| `shade` | mörker i vrår och under fötter, mjuka skuggor, skarp mark långt bort, solstrålar | `0.6`, `0.6`, `soft: 2`, `sharp: 8`, `shafts: 0.4` | en |
| `grade` | bildens färg sist av allt: mättnad, kontrast, värme, mörka hörn, skärpa | `1.05`, `1.04`, `0.05`, `0.25`, `0.15` | en |
| `relief` | bildens alfa blir höjd: fogar, sprickor och bark fångar ljuset | `depth: 0.03` | 64, en per bild |
| `toon` | tecknat: ljuset i toner, skuggan i en egen färg, tuschlinjer | `bands: 2`, `ink: 1.4`; `bands: 0`, `ink: 0.0` för målat utan linjer | en |
| `focus` | skarpt på ett avstånd och mjukt både framför och bakom, som genom en kamera | figurerna skarpa, `blur: 0.6` | en |
| `rim` | en ljus kant mot solen på det som är nära och viktigt | `strength: 0.4`, `width: 0.4`, bara figurer | 64, en per bild |
| `air` | dimman ligger lågt och tunnar ut uppåt | `falloff: 14.0` | en |
| `matter` | en andra bild som säger var ytan blänker (rött), är metall (grönt) och lyser (blått) | `glow: 5.0` för lyktglas | 64, en per bild |
| `cut` | hål där bildens alfa är låg: blad, nät, hår, trasiga segel | `edge: 0.4` | 64, en per bild |
| `mirror` | vattnet speglar det som står över det | `height` vattnets höjd, `ripple: 10.0` | en |
| `far` | en större och grövre skuggkarta, för hus och träd långt bort | `radius` 45–60 | en |
| `sheer` | solen lyser genom: löv, segel, öron | `amount: 0.8` | 64, en per bild |
| `wind` | gräs, löv och flaggor svajar, mer ju högre de når; en figur med skelett gör det inte | gräs `x: 0.4`, löv `x: 0.02`; vrid `phase` med tiden | 64, en per bild |
| `clouds` | molnens skuggor drar över marken: där bilden är mörk är det skugga | `scale: 44.0`, `strength: 0.4` | en |
| `bend` | en figur med skelett, böjd av sina leder | använd `Figure::bends` | 1 024, med 65 536 leder tillsammans |
| `many` | en modell på många platser med ett anrop | allt som det finns fler än ett av; `lined: false` för gräs och löv | 1–4 096 platser i ett anrop, 65 536 i en bild |
| `water` | en yta med vågor som speglar himlen och glittrar i solen | fyra vågor, se exemplet | 16 |
| `glass` | det som syns igenom, eller lägger till sitt ljus (`additive`) | rita det som är längst bort först | se *Taket* nedan |
| `sparks` | små rutor vända mot ögat: gnistor, rök, snö, damm | `Sparks::glowing` | 1–16 384 i ett anrop, 65 536 i en bild |
| `trail` | ett band genom punkter: spåret efter ett svärd | 8–20 punkter | 2–256 punkter i ett |

**Taket** är gemensamt för allt som ritas: `mesh`, `bend`, `many`, `water`, `glass`, `sparks` och `trail` är
tillsammans högst 4 096 anrop, en miljon trianglar och en miljon hörn i en bild.

**En tom lista är ett fel.** `sparks` och `many` med noll saker, och `trail` med färre än två punkter, vägras
(`Arg`), och då uteblir allt som skulle ha ritats efter. En eld som inte har några gnistor just nu ska inte anropa
`sparks` alls: `if !gnistor.is_empty() { … }`.

Delarna `bend` och `many` får komma om varandra, och `glass`, `sparks` och `trail` också. Efter lagret
kommer det platta: text, bilder och knappar, som ligger ovanpå världen.

### Ett exempel med allt

Koden är provad: den står i `crates/vy-sdk/tests/motorn.rs`, och ett test ger den till SDK:ts låtsasvärd, som
vägrar det klienten vägrar, och kontrollerar att den är densamma här. I en sida för klienten läggs `use alloc::vec::Vec;` till.

```rust
use vy_sdk::m3::{
    Air, Clouds, Cut, Far, Focus, Glass, Grade, Instance, Light, Look, Many, Matter, Mesh, Mirror,
    ModelId, Relief, Rim, Scene, Shade, Sheer, Spark, Sparks, Toon, Trail, TrailPoint, Water, Wind,
};
use vy_sdk::prelude::*;
use vy_sdk::space::{look, place, V3};
```

```rust
const MARK: ResourceId = ResourceId(1);
const FIGUR: ResourceId = ResourceId(2);
const LYKTA: ResourceId = ResourceId(3);
const LYKTA_KARTA: ResourceId = ResourceId(4);
const LOV: ResourceId = ResourceId(5);
const MOLN: ResourceId = ResourceId(6);

/// Modellerna, uppladdade en gång: `shapes::…` eller `vy-dev import`, och `m3::upload`.
struct Modeller {
    mark: ModelId,
    lykta: ModelId,
    trad: ModelId,
    vatten: ModelId,
    ruta: ModelId,
}

/// En kväll vid vattnet. `t` är sidans egen tid i sekunder, `(w, h)` fönstret.
fn lager(f: &mut Frame, m: &Modeller, t: f32, (w, h): (f32, f32)) -> Result<(), VyError> {
    let hjalte: V3 = [0.0, 0.0, 0.0];
    let oga: V3 = [0.0, 2.6, -7.0];
    f.scene(&Scene {
        view: look(oga, [0.0, 1.2, 0.0]),
        focal: 0.95 * h,
        centre: [w / 2.0, h / 2.0],
        near: 0.2,
        far: 600.0,
        sun_dir: [-0.62, 0.42, 0.66],
        sun: [1.6, 1.3, 0.95],
        sky: [0.42, 0.5, 0.7],
        ground: [0.3, 0.27, 0.22],
        fog: [0.72, 0.62, 0.6],
        fog_start: 25.0,
        fog_full: 220.0,
        fog_most: 0.5,
        shadow_centre: hjalte,
        shadow_radius: 12.0,
        shadow_reach: 60.0,
        clear: [0.72, 0.62, 0.6],
    })?;
    // 1. Det som står stilla och är ensamt i sitt slag.
    let mut mark = Mesh::new(place([0.0; 3], 0.0));
    mark.image = Some(MARK);
    f.mesh(m.mark, &mark)?;

    // 2. Ljuset och bilden.
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.3,
        bloom_from: 1.1,
        haze: 0.45,
    })?;
    f.light(&Light {
        at: [2.0, 2.4, 1.0],
        color: [9.0, 5.2, 2.2],
        reach: 7.0,
    })?;
    f.shade(&Shade {
        ao_radius: 0.6,
        ao_strength: 0.6,
        soft: 2,
        sharp: 8,
        shafts: 0.4,
    })?;
    f.grade(&Grade {
        saturation: 1.05,
        contrast: 1.04,
        warmth: 0.05,
        vignette: 0.25,
        sharpen: 0.15,
    })?;

    // 3. Vad bilderna är för material.
    f.relief(&Relief {
        image: MARK,
        depth: 0.03,
    })?;
    f.toon(&Toon {
        bands: 2,
        soft: 0.05,
        shadow: [0.62, 0.55, 0.85],
        flat: 0.66,
        ink: 1.4,
        ink_rgb: [0.03, 0.02, 0.03],
        edge: 0.015,
        crease: 55.0,
    })?;
    f.focus(&Focus {
        distance: 7.0,
        sharp: 9.0,
        range: 60.0,
        blur: 0.6,
        size: 2,
    })?;
    f.rim(&Rim {
        image: FIGUR,
        strength: 0.4,
        width: 0.4,
    })?;
    f.air(&Air {
        base: 1.0,
        falloff: 14.0,
    })?;
    f.matter(&Matter {
        image: LYKTA,
        map: LYKTA_KARTA,
        glow: 5.0,
    })?;
    f.cut(&Cut {
        image: LOV,
        edge: 0.4,
    })?;
    f.mirror(&Mirror {
        height: -0.4,
        ripple: 10.0,
    })?;
    f.far(&Far {
        centre: hjalte,
        radius: 60.0,
        reach: 120.0,
    })?;
    f.sheer(&Sheer {
        image: LOV,
        amount: 0.8,
    })?;
    f.wind(&Wind {
        image: LOV,
        x: 0.02,
        z: 0.01,
        phase: (0.9 * t) % core::f32::consts::TAU,
    })?;
    f.clouds(&Clouds {
        image: MOLN,
        scale: 44.0,
        x: (0.008 * t) % 1.0,
        z: (0.011 * t) % 1.0,
        strength: 0.4,
    })?;

    // 4. Figurerna (`Figure::bends`, `Crowd::draw`) och det som är många.
    let lyktor = [-6.0, 2.0, 10.0].map(|x| Instance {
        matrix: place([x, 0.0, 1.0], 0.0),
        tint: [1.0; 3],
    });
    let tradet = [Instance {
        matrix: place([5.0, 0.0, 6.0], 0.7),
        tint: [1.0, 0.95, 0.85],
    }];
    for (modell, bild, lined, instances) in [
        (m.lykta, LYKTA, true, &lyktor[..]),
        (m.trad, LOV, false, &tradet[..]),
    ] {
        f.many(
            modell,
            &Many {
                image: Some(bild),
                gloss: 0.1,
                unlit: false,
                casts: true,
                receives: true,
                lined,
                instances,
            },
        )?;
    }

    // 5. Vattnet, och sist det genomskinliga: glas, gnistor och band.
    f.water(
        m.vatten,
        &Water {
            matrix: place([0.0, -0.4, 14.0], 0.0),
            colour: [0.05, 0.12, 0.15],
            time: t,
            waves: [
                [0.3, 5.0, 0.05, 0.8],
                [1.4, 2.6, 0.03, 1.1],
                [2.5, 1.3, 0.015, 1.5],
                [0.0, 1.0, 0.0, 0.0],
            ],
        },
    )?;
    let mut ruta = Glass::new(place([2.0, 2.4, 1.0], 0.0), 0.35);
    ruta.tint = [1.0, 0.8, 0.5];
    f.glass(m.ruta, &ruta)?;
    let gnistor: Vec<Spark> = (0..12)
        .map(|k| {
            let k = k as f32;
            let upp = (0.7 * t + 0.13 * k) % 1.0;
            Spark {
                at: [2.0 + 0.04 * (k - 6.0), 2.6 + upp, 1.0],
                size: 0.05,
                rgba: [255, 190, 90, (255.0 * (1.0 - upp)) as u8],
                cell: 0,
                turn: 0,
            }
        })
        .collect();
    f.sparks(&Sparks::glowing([3.0, 2.0, 1.0]), &gnistor)?;
    f.trail(
        &Trail {
            image: None,
            tint: [2.0, 2.0, 2.4],
            additive: true,
        },
        &[
            TrailPoint {
                at: [-0.6, 1.0, 0.6],
                width: 0.02,
                rgba: [255, 255, 255, 0],
            },
            TrailPoint {
                at: [0.7, 1.5, 0.8],
                width: 0.3,
                rgba: [255, 255, 255, 200],
            },
        ],
    )?;
    Ok(())
}
```

### Bilderna

En bild på en modell är kvadratisk, med en sida som är en tvåpotens och högst 1 024 pixlar. WebP är
minst. Alfan betyder olika saker beroende på vilken del bilden används i: höjd för `relief`, hål för
`cut`, genomskinlighet för `glass` och `sparks`. Ge därför varje sak sin egen bild när de ska bete sig olika.

### Vad det kostar

- **Sidans egen tid.** En bild får kosta 8 miljoner enheter bränsle, och två i rad över det stoppar sidan.
  En triangel kostar 8 varje gång den ritas, vare sig den syns eller inte. Därför är `sight::Sight` och
  `Things::draw_seen` nästan alltid värda sin plats, och en grövre modell långt bort också
  (`vy-dev import … --triangles 2000`).
- **Bildens budget i pixlar** (SPEC-9.3.3) är en egen räkning bredvid bränslet, och två bilder i rad över den
  stoppar också sidan. Varje triangel kostar rutan den täcker, en gång till i skuggkartan om den kastar skugga, och varje ljus som når
  den gör den dyrare. En ruta
  över hela skärmen, som en himmel, ett hav eller en stor `glass`, kostar alltså mest: ha få sådana ovanpå
  varandra. `vy-cli conformance --stats` och `vy-cli render` skriver vad en bild kostar.
- **Grafikkortet.** `look`, `shade`, `toon`, `focus`, `far` och `mirror` kostar per pixel eller ritar
  scenen en gång till. Ge spelaren ett val: utan `focus`, `mirror`, `far` och `shafts` ser scenen
  fortfarande ut som sig själv på en svag dator.
- **Utan grafikkort** ritas inget lager som har `look`: ytan fylls med `clear`, och klienten säger varför.
- **Laddningen.** En modell laddas upp en gång, en del per bild (`upload_next`). En stor sida läser sina
  modeller ur paketets filer (`res::File`) i stället för att ha dem i koden.

### Titta på det

`vy-cli render <modul.wasm> --out bild.png --size 1280x720 --resource <fil> …` ritar samma bild på en dator
utan grafikkort, bara långsammare. Kör det efter varje ändring av utseendet, och läs vad sidan loggade: ett
fel mitt i lagret ger en bild som ser hel ut men saknar allt som skulle ha kommit efter.


# Del 13: Ett tecknat 3D-spel från början till slut

## Ett tecknat 3D-spel från början till slut

Så bygger du ett spel som Kullen: från en modell i en fil till en strid som går att vinna och förlora.
Guiden är skriven för den som redan har gjort en sida med `docs/SDK.md`, människa eller maskin, och pekar
in i Kullen (`modules/kulle`), som är ett helt spel och går att kopiera ifrån.

**ABI 1.9 och 1.10** har VyberWeb från v0.9.0. Webbvisningen på en egen sajt har dem, och `vy-cli` ritar allt
utan fönster. Vad varje
del av lagret gör, med värden att börja med, står i `docs/3d-lager/MOTORN.md` (i handboken: del 12).

**Manifestet** säger `"abi": "1.9"` och `"memory_max": 128` (8 MB; en enhet är 64 KB). Mallen har `1.0` och 2 MB,
som är för lite för en värld med figurer.

### Börja från Kullen

```sh
vy-dev new mitt-spel --game
```

Det ger ett helt litet spel, inte en tom sida: `modules/kulle` fil för fil, med ditt namn. En figur går, hoppar,
rullar undan och slår. Vakter varnar innan de slår. Upp till fyra spelar i samma rum. Paus, ljud, sparning, telefon
och handkontroll fungerar, och fem som spelar utan bild går igenom reglerna när du kör proven. `CLAUDE.md` i
projektet säger var allt finns och hur de vanliga ändringarna görs. Att ändra en sak i taget i något som fungerar
går fortare än att bygga upp det, och det som saknas syns direkt.

Resten av guiden förklarar varför delarna är som de är. Kullen använder det mesta som står här och
kräver ABI 1.10; sidan `modules/lagret` ritar de delar av lagret som Kullen inte har, i en scen på en skärm.

### 1. Dela spelet i fem filer

| Fil | Vad den vet | Vad den aldrig gör |
| --- | --- | --- |
| `rules/src/lib.rs` | reglerna, i meter och sekunder på marken `[x, z]` | ritar, läser tangenter, vet var ögat är |
| `src/people.rs` | vilken pose varje figur har just nu | ändrar något i striden |
| `src/world.rs` | världen: mark, hus, träd, himmel | |
| `src/fx.rs` | varningar, gnistor, rök och ljus, räknade ur striden som den står | minns något själv |
| `src/lib.rs` | tangenter in, ett steg, ögat, listan, texten på skärmen, ljuden | regler |

Vinsten är att striden går att testa på bråkdelen av en sekund utan en enda bild. `modules/kulle/rules/src/tests.rs`
har testspelare som gör det en spelare ska göra. Testerna kräver att den vinner, att den
som står still förlorar och att samma steg ger samma strid. Skriv den spelaren först: hittar den inget
sätt att vinna gör ingen annan det heller.

Striden berättar vad som hänt genom en lista, `happened`, med vad, var och när. Bilden och ljuden läser
den och reglerna behöver inte veta att de finns.

### 2. Modellerna

```sh
vy-dev import svardsman.glb res                        # hela modellen
vy-dev import skugga.glb res --triangles 2500          # grövre, för många på en gång
vy-dev import trad.glb res --triangles 900 --name trad-langt   # en variant till ur samma fil
vy-dev import min.glb res --moves res/hjalte.vyt       # din figur, med alla rörelser som hjälten har
```

- glTF 2.0 (`.glb` eller `.gltf`), y uppåt och framåt längs +z, med färgen i en PNG vars sida är en
  2-potens på högst 1024. Skelett och klipp följer med, och klippens namn är de du ber om i sidan.
- `import` skriver en `.vyt` och bilden. Lägg båda i manifestets `resources`: bilden med sina mått,
  `.vyt`-filen utan. Sidan läser den med `vy_sdk::res` (SPEC bilaga L.32). Med `include_bytes!` hamnar
  den i modulen i stället, som får vara högst 8 MB; filerna får vara 32 MB var och 192 MB tillsammans med bilderna.
- Riktvärden: huvudpersonen 6 000–14 000 trianglar, en av många 2 500, ett träd nära 2 400 och långt
  bort omkring 1 000.
- **Rörelserna finns redan.** `--moves <figur.vyt>` lägger en annan figurs klipp på din, om lederna heter lika (`Hips`,
  `Spine02`, `RightArm`, `LeftUpLeg` …, som figurer med skelett från Meshy har). Det är hur varje led är vriden som lånas,
  så din figur får vara längre, bredare och stå annorlunda i vila; höften går så långt som dess ben räcker. `--clips Ga,Snurr`
  tar bara några. Spelmallens `res/hjalte.vyt` har femton: vakt, stå, gå, springa, rusa, skydd, fyra hugg, nedslag, hopp,
  rulle, träff och fall. Du behöver alltså bara en figur med skelett, inte en enda köpt rörelse.
- **En ny figur från en bildtjänst** (till exempel Higgsfield): en bild av den rakt framifrån med armarna ut från kroppen,
  bild till 3D, skelett på, och hämta som `.glb` med bilden högst 1024 på sidan. Sedan raden ovan, och `vy-dev gait`
  för stegens längd. Det den håller i handen görs bäst för sig och sätts på `RightHand`.

### 3. Laddningen: så mycket en frame rymmer, plats för plats

En frame får kosta 8 000 000 bränsle, också medan sidan laddar, och klienten håller högst 64 MiB modeller. Låt SDK:t hålla
räkningen på båda:

- **Kroppar ur `vy-dev import`** lägger du i ett förråd, `vy_sdk::store::Store`, med namn och vilka platser som behöver dem.
  Förrådet läser och lämnar över så mycket varje frame rymmer, släpper det som bara andra platser behöver när det blir fullt,
  och vet själv vad varje steg kostar. En `Figure` eller `Things` som är gjord av en kropp gäller så länge sidan lever.
- **Det sidan bygger själv** (mark, murar, en egen fil) blir arbeten i `vy_sdk::load::Loader`. Vikterna mäter
  `vy-cli weigh` ur en körning. Skriv dem aldrig för hand.

```rust
self.store.goes(CAVE);                       // någon går dit
let spent = self.store.frame(0)?;            // varje frame: så mycket som ryms
if !self.store.is_there() { return self.curtain(f, self.store.share()); }
self.store.ahead(TOWN, spent + drawn)?;      // och medan man spelar: nästa plats i förväg
```

Ge en laddande frame inget annat att göra än ridån. Har sidan bara en plats och några få föremål räcker det gamla mönstret,
ett arbete per frame: `loads` i `modules/kulle/src/lib.rs`.

### 4. Figurerna

- **`figure::Figure`** för den som har en egen pose: `clip` ger posen, `go` tar figuren dit en bit i
  taget så att språng går över i hugg utan ryck, `meshes` och `bends` ritar.
- **Lägg klippets träff på reglernas träff.** Reglerna säger att hugget biter efter 0,18 s, klippet att
  svärdet är framme efter 0,56 s. `blow` i `modules/kulle/src/people.rs` spänner vakternas klipp mellan de
  två, så att det syns när det tar; hjältens gör `vy_sdk::moves` ("Kroppen i striden" nedan).
- **`figure::Crowd`** för många av samma: de som springer delar på fem eller sex poser, de som väntar
  likaså, och bara den som slår, träffas eller faller får en egen. Sortera efter pose.
- Marken är sällan platt. Låt en funktion, som `height` i `modules/kulle/rules/src/hill.rs`, svara på hur hög den
  är, och ställ allt på den. Reglerna behöver den inte.

#### Fötter som står

Fötter som glider är det första ögat ser. Tre saker i `vy_sdk::gait` tar bort det, var och en för sig:

1. **Mät klippet.** `vy-dev gait res/hjalte.vyt` säger för varje klipp hur långt ett varv för kroppen, när varje
   fot sätts ned, hur mycket fötterna glider och hur högt sulorna är. `--out matt.rs` skriver samma tal som
   konstanter, att klippa ur till `src/steg.rs`. Gissa inte steglängden: svärdsmannens springklipp i `modules/kulle` är 3,7 m
   långt på 0,73 s.
2. **Driv varvet med meter, inte med klockan.** `Stride::goes(meter, GÅ.round)` håller var i varvet han är, och
   `Stride::fell(förut, GÅ.falls)` säger när en fot kom ned, för ljudet och dammet.
3. **Håll fötterna när han står, vänder eller kliver åt sidan.** `Feet::new(Legs::usual(asset)?)` och
   `feet.stand(...)` efter att posen är tagen: en fot ligger kvar där den är tills kroppen har kommit för långt
   ifrån den, och tar då ett steg. I trappor sänks höften tills båda når.

`vy_sdk::limb` är samma böjning för sig: `Limb::reach` för en hand till ett rep eller en fot till en sten.

#### Slagets takt

`vy_sdk::beat::Beat { warn, blow, open }` är ett slags tre tider. Reglerna frågar `went(förut, nu)`, som säger
`Bites` i exakt ett steg hur långt steget än är. Posen frågar `draws`, `lands` och `rests`: slaget dras tillbaka,
hålls, släpps och är snabbast just när det biter. `stop(hårt)` är hur länge båda står stilla vid träffen (det hör
till reglerna), `flinch` och `shake` är ryckt i kroppen och i ögat (låt spelaren stänga av det). `Tokens` håller hur
många som får slå samtidigt. `vy_sdk::ways` är vägen runt det som står emellan, ur några få punkter lagda för hand.

#### Striden, färdig att ta

`vy_sdk::fight` är striden ur ett stort spel, med dess egna tal: hugg i rad, ett tungt som man håller och släpper, ett
skydd som parerar de första 0,2 sekunderna, en rulle som inget biter på, rusning, ett hugg ned ur ett språng, och en
andning som rulle, rusning, tungt hugg och ett buret slag tar av. Skriv inte om den: ta den, spela den, och ändra sedan talen.
`wards` vänder skyddet mot den som slår först, och `round_about` gör att ingen går igenom en annan eller trycks in i en mur.

- `Fighter::step(&Arms::SWORD, &ask, står_på_marken, dt)` säger vart kroppen ska och, i exakt ett steg, att ett hugg
  biter (`Out::hit`). Vem det når frågar spelet själv med `Hit::reaches`. `Fighter::takes(var, &Blow)` säger vad ett slag
  mot honom blev: förbi, i sista stund, parerat, buret eller träff.
- Det som gör att han lyder handen står redan i den: ett tryck lite för tidigt väntar, en rulle, ett språng och ett skydd
  tar honom ur ett hugg som inte har bitit, och nästa hugg i raden börjar innan det förra är hemma.
- `aims` väljer vem ett hugg gäller. `Poise` är fotfästet hos den som slås: är det slut raglar han, öppen för allt.
- `Arms` har svärd, tvåhandssvärd, hammare, spjut och nävar. Ett eget vapen är en rad tal.

#### Kroppen i striden

`vy_sdk::moves::Moves` rör en figur efter en `Fighter`, med ett anrop per bild. Klippen är bara inspelningar; det som gör
dem levande läggs på här: hugget dras tillbaka, hålls ett andetag och släpps allt fortare tills det biter just när
reglerna säger det, höften går före axlarna, tyngden går bak och sedan fram över fötter som står, språnget lutar in i
svängen, landningen tas med knäna, och den som blir träffad kastas åt det håll slaget kom.

1. Figuren ska ha de vanliga namnen på lederna (`Hips`, `Spine02`, `Spine`, `Head`, `RightArm`, `LeftUpLeg` …).
2. `Clips::SWORD` säger vilka klipp som används och var i dem ett hugg börjar, är draget, biter och är över. Har figuren
   egna klipp skriver du en egen `Clips`. Ett klipp som saknas ersätts av vakten.
3. `Steps` är hur långt ett varv av gång, språng och rusning för honom: talen ur `vy-dev gait`.
4. `moves.frame(&mut figur, (&fighter, &Arms::SWORD), &Stands { at, y, calm }, &height, (tid, dt))`. Sedan säger
   `moves.cuts()` när bladet skär luften och `moves.fell()` vilken fot som kom ned.

Kullen (`modules/kullen`) är hela exemplet: `rules/src/lib.rs` har striden, `src/people.rs` kroppen, `src/fx.rs`
gnistorna och ljuset efter bladet, `src/lib.rs` skaket i ögat. Spelmallen (`modules/kulle`, det `vy-dev
new --game` ger) har samma strid. Rörelserna i `res/hjalte.vyt` läggs på en egen figur med `vy-dev import --moves`.

#### Kameran bakom ryggen

`vy_sdk::follow::Follow` vrids av spelaren och hittar sin egen plats: tillbaka från axeln så långt det är fritt, över
den andra axeln när något är i vägen, upp när det inte finns plats alls. In går den fort och ut långsamt, och aldrig in
i en vägg. Den ställer en enda fråga till sidan, `open(p)`: får ögat vara här? Med `Held::foe` satt hålls en hög
motståndare i bild ända upp. `Veil` säger vilka saker som skymmer: rita dem som `Glass` med `veil.left(k)` som
täckning, och utan sitt `Mesh`, så länge talet är under 1. En `Shape` räknas en gång per modell, vid laddningen.

Tar det emot bakom honom provar ögat först sin egen axel, sedan de närmaste ställena åt sidan, och ju närmare det
måste vara desto mindre åt sidan står det, annars är han ur bild. `Eye::jolted(beat::jolt(ålder, hur_hårt))` är ett hårt
eget slag som känns i ögat, en decimeter in och tillbaka. Låt den som spelar stänga av det.

#### Siktet

Med handkontroll och på telefon finns ingen mus att sikta med. `vy_sdk::aim::Aim` hittar den närmaste framför sig, och
först den som är på väg att slå. `strikes` låter ett slag gå till den vänster spak pekar på, inte till den ögat råkar vara
på. Ett ryck åt sidan med höger spak eller fingret går vidare till nästa på den sidan, en gång för varje ryck, och finns
ingen där är ögat ens eget en stund. `turns` vrider kameran mjukt, uppåt för den som flyger, och står stilla för den man
har vid tårna. `locks` låser blicken med en tangent. `closes` är hur långt ut hörnen runt den man siktar på är.

#### Gnistor och det som hände

`vy_sdk::burst` är gnistor som följer av ett nummer och en ålder: reglernas lista över vad som hänt räcker, och inget
minns mellan två bilder. `Burst::air` faller, `Burst::water` stiger. `vy_sdk::once::Once` släpper igenom samma händelse
en gång, också när rummet rättar den, och `Takes` väljer en annan inspelning än den förra.

#### Det spelaren gör

`vy_sdk::acts` är en lista över vad man kan göra, var och en med en tangent, en musknapp och en knapp på
handkontrollen: `Act::mouse("hew", button::PRIMARY).or(key::E).pad(pad::WEST)`. Sidan frågar efter handlingen och
aldrig efter knappen: `takes` en gång för varje tryck, `holds` så länge den hålls, `way` för åt vilket håll och
`looks` för musen eller spaken. `rests` när en meny öppnas gör att det som hölls då inte räknas förrän det släppts
och tryckts igen. En skärm som visar mer än sextio bilder i sekunden har bilder utan ett steg i reglerna: det som
trycktes ska vänta tills `Table::frame` har frågat efter det (`press` i Kullens `src/lib.rs`). `sign` ger knappens namn, för det spelaren använde sist, så att skärmen säger rätt. Spelaren kan
byta knappar (`sets`), och `kept` är vad som ska sparas av det. Telefonens knappar är handkontrollens
(`docs/SDK.md`, "Handkontroll").

#### Det som sparas

`vy_sdk::keep::Saves` skriver ett nummer före det som sparas, som säger vilken form det har. Nästa gång formen ändras
får den ett nytt nummer, och en funktion läser den gamla. Det som ingen kan läsa läggs åt sidan under ett eget namn
och skrivs aldrig över; finns ingen plats att lägga det på sparas inget nytt, och `Loaded::Stays` säger det. `takes_up` låter det gå vidare när mer var gjort i det än i det nya. `Shelf` håller samma sak under spelarens Vy-ID på sidans egen sajt, så att den som byter dator
hittar sitt spel. Har båda ställena gått vidare var för sig frågar den vilket som ska gälla och rör inget tills den
fått svar. Manifestet ska begära `storage`, och för Vy-ID `identity` och `net` mot den egna sajten.

### 5. Listan, i ordning

Lagret tar sina delar i en bestämd ordning och vägrar en som kommer för sent (`E_DL_STATE`):

`scene` · `mesh` · `look` · `light` · `shade` · `grade` · `relief` · `toon` · `focus` · `rim` · `air` ·
`matter` · `cut` · `mirror` · `far` · `sheer` · `wind` · `clouds` · `bend` och `many` · `water` ·
`glass` · `sparks` · `trail`

Allt utom `scene` går att hoppa över. En delning som brukar bli rätt: himmel, mark och det figurerna håller
som `mesh`, figurer som `bend`, allt annat som `many`.

### 6. Så blir det tecknat

Måtten är prövade i flera spel och är nästan desamma i alla. Börja med dem och ändra färgerna, inte linjerna.

| Del | Mått | Vad som händer annars |
| --- | --- | --- |
| `Toon` | `bands: 2`, `soft: 0.05`, `flat: 0.66`, `ink: 1.4`, `edge: 0.015`, `crease: 55.0` | utan `flat` ser målade ytor ut som plast |
| `Toon::shadow` | en kall färg: `[0.62, 0.53, 0.86]` i solnedgång, `[0.62, 0.66, 0.9]` i morgonljus | grå skuggor ser smutsiga ut |
| `Shade` | `ao_radius: 0.6`, `ao_strength: 0.6–0.75`, `soft: 2`, `sharp: 8` | figurerna svävar |
| `Look` | `bloom: 0.3–0.4` från `1.1` | det som lyser ser ut som papper |
| `Focus` | figurerna skarpa, `blur: 0.55–0.7` långt bort | bakgrunden stör striden |
| `Scene` | dimma i himlens färg, `fog_most` 0,36–0,6 ute | världen tar slut i en kant |

- **Solen snett mot ögat** ger långa skuggor och ljusa kanter. Då behöver huvudpersonen ett eget svagt
  ljus över axeln, annars är ryggen svart.
- **`Many { lined: false }`** för gräs, blad och skog långt bort. En linje runt varje strå är svart kludd.
- **Kantljus (`rim`)** bara på figurer som är stora i bild. På små blir det vita prickar.
- **Himlen** är en målad bild på en kupol runt ögat. Ett varv räcker sällan till: lägg bilden fyra
  gånger, varannan spegelvänd, så är den skarp och utan skarv.
- **Skuggan** har två kartor: `Scene::shadow_radius` 12–13 m runt striden, och `far` för hus och träd.

### 7. Att det är rättvist

- Varje slag varnar först, och varningen är formen på det som kommer. Kullens vakter varnar i knappt
  en sekund; något stort behöver mer.
- Alla får komma nära men bara en till fyra slå på samma gång. De andra håller en ring.
- Mitt i en rullning träffar ingenting, och efter en träff får spelaren en stund i fred: 0,7 s i Kullen, mer där många slår.
- Spara en tangent som trycks för tidigt: 0,22 s i `vy_sdk::fight`. Utan det känns spelet segt.
- Håll allt stilla i tre hundradelar när svärdet tar. Det är den billigaste kraften som finns.

#### Någon som spelar utan bild

`vy_rules::trial::plays` låter någon spela reglerna från början till slut, många gånger, så sent och så förstrött som en
människa: `Human::NEW` svarar efter fyra tiondelar och tänker på annat en fjärdedel av tiden, `USUAL` och `GOOD` är
snabbare, och `POOR` är sju tiondelar sen: det den inte kommer igenom är en vägg. `trial::Minds` låter den bestämma sig en
gång för varje slag den ser, så ofta som du säger. Utan det kastar den tärning varje steg och kommer undan förr eller
senare, som ingen människa gör. Den säger hur många som vann, hur lång tid det tog och hur många gånger de föll. Skriv testspelaren före
grafiken, och kör om den varje gång en siffra ändras. `trial::corners` går in i varje hörn av en plats och säger var man
kommer in och inte ut. Kullens `rules/src/tests.rs` har båda.

#### Bilderna och texterna

`vy-cli shots sida.vyp lista.txt --out bilder` tar många bilder ur ett bygge och skriver vad varje bildruta kostade. En
rad är en bild: ett namn, ett fönster och vad som görs.

```text
# namn     fönster      vad som görs
strid      1280x800     until:Spela tap:Spela mouse:235,0 down:W wait265 up:W press:E wait12 shot
telefon    844x390@2    until:Spela pad:START wait2 pad:left=0.3,-1 wait150
```

`until:` väntar på en text, `tap:` trycker på en, `down:`, `up:` och `press:` är tangenter, `mouse:` är den låsta musen,
`pad:` handkontrollen, `size:` ett annat fönster, och `again` stänger sidan och öppnar den med det den sparat. `--against <katalog>` jämför med bilderna från förra gången. Bygg
med funktionen `shots` i `vy-sdk` så kan raden också säga `plats=grottan`, och sidan frågar med
`vy_sdk::shots::said("plats")`.

`mock::with(|m| m.crowds(fönster, 24.0))` i ett prov säger vilka texter och knappar som ligger på varandra, sticker ut
ur fönstret eller är för små att trycka på. Gå igenom varje meny i fyra fönster: datorns, telefonens på sidan, en liten
telefon och en som hålls upp. `Table::alters` ställer spelet i det läge menyn hör till.

### 8. Vad det kostar

En triangel kostar 8 bränsle, en byte i listan 8, en byte i en modell som laddas upp 4 och en byte som
läses ur en fil 1, av 8 000 000 per frame.

| Scen | Dyraste bilden | Vad som kostar mest |
| --- | --- | --- |
| en boss på några tusen trianglar i en sal | 47 % | figurerna och salen |
| en trängsel | 70 % | 44 figurer på 2 500 trianglar |
| en äng med skog | 79 % | omkring 300 tuvor gräs och 116 träd |

`vy-cli conformance --stats` skriver talen för varje fall. Rita bara det ögat ser: räkna gräset
per tuva, och de utanför bilden kommer aldrig i listan. För sakerna i en värld gör SDK:t det:
`sight::Sight::new` en gång per frame och `Things::draw_seen` i stället för `draw`
(`docs/SDK.md`, del 2 i handboken).

### 9. Fel som är lätta att göra

- **Ett fel mitt i en bild avbryter resten av den**, och bilden ser ändå ut som en bild. `vy-cli render`
  och `vy-cli conformance` skriver vad sidan loggade. Läs det varje gång.
- `tint` på `mesh`, `bend` och `many` ligger i 0–2. Ett träffsken på 2,5 vägras, och då försvinner allt
  som skulle ha ritats efter. På `glass` och `sparks` går det till 64.
- Färger i `tint` är ljus, inte en färgs byte: 0,5 är inte halvvägs till vitt för ögat.
- En knapps nod-id ska vara negativt, annars finns knappen inte för musen.
- Ett ljud på en sekund är för mycket för en frame. Räkna några tusen sampel åt gången.
- En klippningsrörelse som själv går framåt flyttar figuren två gånger. Namnge höften i `clip`.
- Bygg inte upp en modell varje frame. Ladda upp den en gång och flytta dess matris.

### 10. Klart är det när

1. testspelaren vinner, den nya klarar det också till slut, och den som står still förlorar,
2. sidan har minst tre fall i `conformance/cases.toml`: starten, mitt i striden och den dyraste bilden,
3. inget fall loggar fel och ingen frame är över budgeten,
4. knappen går att klicka på och hela spelet går att spela med tangentbordet,
5. `Role::Image` på hela sidan beskriver scenen för den som inte ser den.


# Del 14: ABI 1.6: hur ljuset faller

## Vy ABI 1.6 – tillägg till 1.5

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.6`; testet \
`spec_i_1_1_abi_1_6_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.5.md` gäller oförändrat; det \
här är det 1.6 lägger till. ABI 1.6 är fryst sedan v0.9.0 (SPEC-I.1.2). Normativ \
text står i `SPEC.md` bilaga I; detta är registret.

- ABI-version: 1.6 (`abi_version()` returnerar 106; `vy_init` får `abi_minor` 6).

### Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 46 | `dl_shade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, hur ljuset faller (SPEC-I.2.2) |
| 47 | `dl_grade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, bildens färg (SPEC-I.2.3) |
| 48 | `dl_relief(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, relief i en bild (SPEC-I.2.4) |

### Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x0F | `SHADE` | ao_radius, ao_strength: f32; soft, sharp: u8; shafts: f32 | 15 |
| 0x10 | `GRADE` | saturation, contrast, warmth, vignette, sharpen: f32 | 21 |
| 0x11 | `RELIEF` | image: u16; depth: f32 | 7 |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `RELIEF` i en lista | högst 64, en för varje bild | SPEC-I.2.1 |
| vad `dl_shade`, `dl_grade` och `dl_relief` läser | 20, 20 och 8 byte | SPEC-I.2.2–I.2.4 |
| `dl_shade` läser | ao_radius, ao_strength: f32; soft, sharp: i32; shafts: f32 | SPEC-I.2.2 |
| `dl_relief` läser | image: i32; depth: f32 | SPEC-I.2.4 |
| `ao_radius`, `ao_strength` | 2^-20–16, 0–1 | SPEC-I.2.2 |
| `soft`, `sharp`, `shafts` | 0–4, 1–16, 0–4 | SPEC-I.2.2 |
| `saturation`, `contrast`, `warmth`, `vignette`, `sharpen` | 0–2, 0,5–2, −1–1, 0–1, 0–1 | SPEC-I.2.3 |
| reliefens `depth` | 2^-20–1 | SPEC-I.2.4 |
| skuggan i vrår och strålarna | 16 punkter i 16 vridningar (0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5), 32 steg | SPEC-I.3.2, SPEC-I.3.7 |


# Del 15: ABI 1.7: Brev

## Vy ABI 1.7 – tillägg till 1.6

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.7`; testet \
`spec_j_1_1_abi_1_7_listing` i `vy-cli` fallerar när filen avviker från \
konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.6.md` gäller oförändrat; det \
här är det 1.7 lägger till. ABI 1.7 är fryst sedan v0.9.0 (SPEC-J.1.2). Normativ \
text står i `SPEC.md` bilaga J; detta är registret.

- ABI-version: 1.7 (`abi_version()` returnerar 107; `vy_init` får `abi_minor` 7).

### Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 49 | `msg_device(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, enheten, capability `messaging` (SPEC-J.2.2) |
| 50 | `msg_seal(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, försegla, capability `messaging` (SPEC-J.2.3) |
| 51 | `msg_open(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, öppna, capability `messaging` (SPEC-J.2.4) |

### Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 22 | `MSG_DONE` | begärans id | 0, eller en felkod | ptr | len |

### Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 8 | `messaging` |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `msg_device`: åtgärden | 1 byte: 1 publicera, 2 bevisa | SPEC-J.2.2 |
| `msg_device`: frågan efter åtgärden | 1–1024 byte | SPEC-J.2.2 |
| `msg_seal`: mottagaren | 1 och ett nyckelpaket med längden i 2 byte, eller 2 och en session (16 byte) | SPEC-J.2.3 |
| `msg_seal` och `msg_open`: nyttolastens art | 1 byte: 0 text, 1 sidans data | SPEC-J.2.3 |
| `msg_seal`: texten, och allt `msg_seal` läser | högst 32768 byte, högst 40960 byte | SPEC-J.2.3 |
| `msg_open`: kuvertet | 1–40960 byte | SPEC-J.2.4 |
| lägen i svaret från `msg_open` | 0 skrivit till, 1 förfrågan, 2 ny nyckel eller enhet | SPEC-J.2.4 |
| begäranden som väntar på svar | högst 16 | SPEC-J.2.6 |
| begäranden per minut | 600 | SPEC-J.2.6 |
| tryckets fönster när klienten behöver fråga | 1000 ms | SPEC-J.2.2, SPEC-J.2.3 |


# Del 16: ABI 1.8: förseglad text

## Vy ABI 1.8 – tillägg till 1.7

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.8`; testet \
`spec_k_1_2_bilaga_k_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.7.md` gäller \
oförändrat; det här är det 1.8 lägger till. ABI 1.8 är fryst sedan v0.9.0 (SPEC-K.1.2). \
Normativ text står i `SPEC.md` bilaga K; detta är registret.

- ABI-version: 1.8 (`abi_version()` returnerar 108; `vy_init` får `abi_minor` 8).
- Ingen ny capability: importerna gäller en förseglad sida, en med `messaging` {sealed: true} (SPEC-K.2.1, SPEC-8.2.7).

### Importer (10)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 52 | `msg_hold(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, ett brev som handtag (SPEC-K.2.3) |
| 53 | `msg_measure(letter: i32, w: f32, look: i32) -> i32` | `(i32, f32, i32) -> i32` | förseglad text, höjden i en fast stil (SPEC-K.2.4) |
| 54 | `dl_letter(letter: i32, x: f32, y: f32, w: f32, look: i32, color: i32, flags: i32) -> i32` | `(i32, f32, f32, f32, i32, i32, i32) -> i32` | förseglad text, ett brev i listan (SPEC-K.2.5) |
| 55 | `sem_letter(node_id: i32, letter: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, brevet i klientens träd (SPEC-K.2.6) |
| 56 | `msg_talk(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, ett samtal (SPEC-K.2.7) |
| 57 | `dl_compose(talk: i32, node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32, max: i32) -> i32` | `(i32, i32, f32, f32, f32, f32, i32, i32, i32) -> i32` | förseglad text, klientens skrivruta (SPEC-K.2.8) |
| 58 | `dl_find(node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32) -> i32` | `(i32, f32, f32, f32, f32, i32, i32) -> i32` | förseglad text, klientens sökruta (SPEC-K.2.9) |
| 59 | `msg_forward(letter: i32, talk: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, vidarebefordra (SPEC-K.2.10) |
| 60 | `msg_copy(letter: i32) -> i32` | `(i32) -> i32` | förseglad text, kopiera (SPEC-K.2.11) |
| 61 | `msg_drop(handle: i32) -> i32` | `(i32) -> i32` | förseglad text, släppa ett handtag (SPEC-K.2.12) |

### Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 23 | `MSG_SIZE` | begärans id | 0, eller en felkod | höjd × 100 | bredden den mättes vid |
| 24 | `MSG_SENT` | samtalets handtag | 0, eller en felkod | ptr | len |
| 25 | `MSG_SHOW` | brevets handtag | y × 100 i brevet | 0 | 0 |

### Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x12 | `LETTER` | x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8 | 27 |
| 0x13 | `COMPOSE` | x, y, w, h: f32; talk: u32; node: u32; look: u8; color: u32; max: u32 | 34 |
| 0x14 | `FIND` | x, y, w, h: f32; node: u32; look: u8; color: u32 | 26 |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| brev, samtal och text i en instans | högst 4096 brev, 64 samtal och 16 MiB | SPEC-K.2.2 |
| `msg_hold`: kuvertet | 1–40960 byte | SPEC-K.2.3 |
| de fasta stilarna (`look` 0–3) | rollen `ui`, vikten 400, 14, 16, 20, 24 logiska pixlar | SPEC-K.2.4 |
| `msg_measure`: bredden | 192–16384 logiska pixlar, avrundad nedåt till 64 | SPEC-K.2.4 |
| par av bredd och stil per brev | högst 4 | SPEC-K.2.4 |
| `dl_letter`: flaggor | bit 0 (1): användaren får markera | SPEC-K.2.5, SPEC-K.4.3 |
| `msg_talk`: mottagaren | högst 40960 byte, som i `msg_seal` | SPEC-K.2.7 |
| `dl_compose` och `dl_find`: rutan | minst 16 logiska pixlar åt varje håll; `max` 1–32768 byte | SPEC-K.2.8, SPEC-K.2.9 |
| begäranden | högst 16 som väntar och 600 i minuten, med bilaga J:s | SPEC-K.2.14 |


# Del 17: ABI 1.9: figurer, många av dem, och handkontroll

## Vy ABI 1.9 – tillägg till 1.8

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.9`; testet \
`spec_l_1_2_bilaga_l_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.8.md` gäller \
oförändrat; det här är det 1.9 lägger till. ABI 1.9 är fryst sedan v0.9.0 (SPEC-L.1.2). \
Normativ text står i `SPEC.md` bilaga L; detta är registret.

- ABI-version: 1.9 (`abi_version()` returnerar 109; `vy_init` får `abi_minor` 9).
- Ingen ny capability: hud och leder, gnistor och band, ritstil, skärpedjup, kantljus, luft, vatten, många av samma och material i 3D-lagret, paketets egna filer och handkontrollen (SPEC bilaga L).

### Importer (19)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 62 | `m3_skin(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell med hud (SPEC-L.2.1) |
| 63 | `dl_bend(model: i32, ptr: i32, joints: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell böjd av sina leder (SPEC-L.2.2) |
| 64 | `dl_sparks(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, gnistor vända mot ögat (SPEC-L.4.1) |
| 65 | `dl_trail(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, ett band vänt mot ögat (SPEC-L.4.2) |
| 66 | `dl_toon(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret ritat tecknat, i toner med tuschlinjer (SPEC-L.6.2) |
| 67 | `dl_focus(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret skarpt på ett avstånd och mjukt framför och bakom (SPEC-L.8.2) |
| 68 | `dl_rim(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, kantljus i motljus på en bilds ytor (SPEC-L.10.2) |
| 69 | `dl_air(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, dimman och diset tunnare med höjden (SPEC-L.12.2) |
| 70 | `dl_water(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell ritad som vatten med vågor (SPEC-L.14.2) |
| 71 | `dl_many(model: i32, ptr: i32, count: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell ritad många gånger (SPEC-L.16.2) |
| 72 | `dl_matter(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, en bilds karta för glans och sken (SPEC-L.18.2) |
| 73 | `dl_cut(image: i32, edge: f32) -> i32` | `(i32, f32) -> i32` | 3D-lagret, hål i en bilds ytor där alfan är under en kant (SPEC-L.20.2) |
| 74 | `dl_mirror(height: f32, ripple: f32) -> i32` | `(f32, f32) -> i32` | 3D-lagret, vattnet speglar det som står över det (SPEC-L.22.2) |
| 75 | `dl_far(x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32` | `(f32, f32, f32, f32, f32) -> i32` | 3D-lagret, en andra skuggkarta där den första inte når (SPEC-L.24.2) |
| 76 | `dl_sheer(image: i32, amount: f32) -> i32` | `(i32, f32) -> i32` | 3D-lagret, solen genom en bilds ytor bakifrån (SPEC-L.26.2) |
| 77 | `dl_wind(image: i32, x: f32, z: f32, phase: f32) -> i32` | `(i32, f32, f32, f32) -> i32` | 3D-lagret, vinden flyttar en bilds hörn efter deras höjd (SPEC-L.28.2) |
| 78 | `dl_clouds(image: i32, scale: f32, x: f32, z: f32, strength: f32) -> i32` | `(i32, f32, f32, f32, f32) -> i32` | 3D-lagret, en bild över solens ljus, molnens skuggor (SPEC-L.30.2) |
| 79 | `res_read(id: i32, at: i32, dst_ptr: i32, max: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | paketets egna rådatafiler (SPEC-L.32.1) |
| 80 | `dl_picture(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, tint: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | display list, en del av en bild filtrerad och färgad (SPEC-L.34.1) |

### Event-typer

| Typ | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 13 | `PAD` | knappar | vänster spak: x, y | höger spak: x, y | avtryckare: vänster, höger |

#### Handkontrollens knappar (`a` i `PAD`, SPEC-L.33.1)

| Bit | Knapp |
| --- | --- |
| 0 | nedre (A, kryss) |
| 1 | högra (B, cirkel) |
| 2 | vänstra (X, fyrkant) |
| 3 | övre (Y, triangel) |
| 4 | vänster axelknapp |
| 5 | höger axelknapp |
| 6 | den vänstra mittknappen (visa, välj) |
| 7 | den högra mittknappen (meny, start) |
| 8 | vänster spak intryckt |
| 9 | höger spak intryckt |
| 10 | styrkors upp |
| 11 | styrkors ned |
| 12 | styrkors vänster |
| 13 | styrkors höger |

En spak och paret avtryckare är två 16-bitarstal i ett: det första i de lägre bitarna. Spakarna går från −32767 till 32767, avtryckarna från 0 till 32767.

### Opkoder

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x15 | `BEND` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8; joints: u16; joint[joints][12]: f32 | 74 + 48 · joints |
| 0x16 | `SPARKS` | image: u16; tint[3]: f32; cells, flags: u8; count: u16; spark[count]: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16 | 19 + 24 · count |
| 0x17 | `TRAIL` | image: u16; tint[3]: f32; flags: u8; count: u16; point[count]: x, y, z, width: f32; r, g, b, a: u8 | 18 + 20 · count |
| 0x18 | `TOON` | bands: u8; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32 | 46 |
| 0x19 | `FOCUS` | distance, sharp, range, blur: f32; size: u8 | 18 |
| 0x1A | `RIM` | image: u16; strength, width: f32 | 11 |
| 0x1B | `AIR` | base, falloff: f32 | 9 |
| 0x1C | `WATER` | model: u32; m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32 | 133 |
| 0x1D | `MANY` | model: u32; image: u16; gloss: f32; flags: u8; count: u16; instance[count]: m[12], tint[3]: f32 | 14 + 60 · count |
| 0x1E | `MATTER` | image, map: u16; glow: f32 | 9 |
| 0x1F | `CUT` | image: u16; edge: f32 | 7 |
| 0x20 | `MIRROR` | height, ripple: f32 | 9 |
| 0x21 | `FAR` | x, y, z, radius, reach: f32 | 21 |
| 0x22 | `SHEER` | image: u16; amount: f32 | 7 |
| 0x23 | `WIND` | image: u16; x: f32; z: f32; phase: f32 | 15 |
| 0x24 | `CLOUDS` | image: u16; scale: f32; x: f32; z: f32; strength: f32 | 19 |
| 0x25 | `PICTURE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; tint: u32 | 31 |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `m3_skin`: ett hörn | 44 byte: x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8; a0, a1, a2, a3: u8; b0, b1, b2, b3: u8 | SPEC-L.2.1 |
| `m3_skin`: `len` | 12–8883596 byte | SPEC-L.2.1 |
| leder i en modell och en `BEND` | 1–256; ett hörns fyra vikter summerar till 255 | SPEC-L.2.1, SPEC-L.2.2 |
| `dl_bend`: det den läser | 72 byte och 48 per led: m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32; joints × J[12]: f32 | SPEC-L.2.2 |
| `BEND` i en lista | högst 1024 med sammanlagt högst 65536 leder; var och en räknas som en `MESH` | SPEC-L.2.3 |
| `dl_sparks`: det den läser | 24 byte (image: i32; tint[3]: f32; cells: i32; flags: i32; count × spark) och 24 per gnista: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16 | SPEC-L.4.1 |
| `dl_trail`: det den läser | 20 byte (image: i32; tint[3]: f32; flags: i32; count × point) och 20 per punkt: x, y, z, width: f32; r, g, b, a: u8 | SPEC-L.4.2 |
| gnistor och punkter | 1–16384 gnistor i en `SPARKS`, i ett rutnät om 1–16 rutor per sida; 2–256 punkter i en `TRAIL` | SPEC-L.4.1, SPEC-L.4.2 |
| `SPARKS` och `TRAIL` i en lista | högst 65536 gnistor; var och en räknas som en `MESH` med 2 trianglar och 4 hörn per gnista och 2 · (count − 1) trianglar och 2 · count hörn per band | SPEC-L.4.3 |
| `dl_toon`: det den läser | 48 byte: bands: i32; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32; `bands` 0–4, `soft` 0–0,25, `shadow` 0–2, `flat` 0–1, `ink` 0–4, `ink_rgb` 0–1, `edge` 0,001–1, `crease` 0–180; högst en `TOON` i en lista, efter dess `LOOK` | SPEC-L.6.1, SPEC-L.6.2 |
| `dl_focus`: det den läser | 20 byte: distance, sharp, range, blur: f32; size: i32; `distance` och `sharp` 0–1000000, `range` 0,001–1000000, `blur` 0–1, `size` 1–4; högst en `FOCUS` i en lista, efter dess `LOOK` och `TOON` | SPEC-L.8.1, SPEC-L.8.2 |
| `dl_rim`: det den läser | 12 byte: image: i32; strength, width: f32; `strength` 0–16, `width` 0,01–1; högst 64 `RIM` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.10.1, SPEC-L.10.2 |
| `dl_air`: det den läser | 8 byte: base, falloff: f32; `base` ±1048576, `falloff` 0,001–1048576; högst en `AIR` i en lista, efter dess `LOOK` | SPEC-L.12.1, SPEC-L.12.2 |
| `dl_water`: det den läser | 128 byte: m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32; `m` och `time` ±1048576, `colour` 0–4, `angle` ±1000, `length` 0,01–100000, `height` 0–1000, `speed` ±100000; högst 16 `WATER` i en lista, efter dess `LOOK` och `BEND`, var och en räknad som en `MESH` | SPEC-L.14.1, SPEC-L.14.2 |
| `dl_many`: det den läser | 12 + 60 · count byte: image: i32; gloss: f32; flags: i32; count × (m[12]: f32; tint[3]: f32); count 1–4096, högst 65536 instanser i en lista, var och en räknad med modellens trianglar och hörn; `flags` som `dl_mesh`, och 8 `utan linjer` | SPEC-L.16.1, SPEC-L.16.2, SPEC-L.17.2 |
| `dl_matter`: det den läser | 12 byte: image, map: i32; glow: f32; `glow` 0–64; högst 64 `MATTER` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.18.1, SPEC-L.18.2 |
| `dl_cut`: det den tar | bildens nummer och `edge` 0.01–1, inget minne; högst 64 `CUT` i en lista, en för varje bild, utan krav på `LOOK` | SPEC-L.20.1, SPEC-L.20.2 |
| `dl_mirror`: det den tar | planets `height`, belopp högst 1048576, och `ripple` 0–64, inget minne; högst en `MIRROR` i en lista, efter dess `LOOK` | SPEC-L.22.1, SPEC-L.22.2 |
| `dl_far`: det den tar | kartans mitt, `radius` och `reach`, belopp högst 2^20 och `radius` och `reach` minst 2^-20, inget minne; högst en `FAR` i en lista | SPEC-L.24.1, SPEC-L.24.2 |
| `dl_sheer`: det den tar | bildens nummer och `amount` 0–4, inget minne; högst 64 `SHEER` i en lista, en för varje bild, efter dess `LOOK` | SPEC-L.26.1, SPEC-L.26.2 |
| `dl_wind`: det den tar | bildens nummer, `x` och `z` −1–1 och `phase` 0–6.2831855, inget minne; högst 64 `WIND` i en lista, en för varje bild, utan krav på `LOOK` | SPEC-L.28.1, SPEC-L.28.2 |
| `dl_clouds`: det den tar | bildens nummer, `scale` 0.01–1048576, `x`, `z` och `strength` 0–1, inget minne; högst en `CLOUDS` i en lista, utan krav på `LOOK` | SPEC-L.30.1, SPEC-L.30.2 |
| `res_read`: det den ger | högst `max` byte ur resursen `id` från byte `at`, eller hur mycket som är kvar med `max` 0; bara rådata, `application/octet-stream` | SPEC-L.32.1, SPEC-L.32.2 |
| `dl_picture`: det den tar | det `dl_sprite` tar med en färg `0xRRGGBBAA` i stället för `flags`; filtret når högst 4 källpixlar från målpixelns mitt | SPEC-L.34.2, SPEC-L.35.2, SPEC-L.35.4 |


# Del 18: ABI 1.10: ljud i rymden

## Vy ABI 1.10 – tillägg till 1.9

Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.10`; testet \
`spec_m_1_2_bilaga_m_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \
avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.9.md` gäller \
oförändrat; det här är det 1.10 lägger till. ABI 1.10 är fryst sedan v0.9.0 (SPEC-M.1.2). \
Normativ text står i `SPEC.md` bilaga M; detta är registret.

- ABI-version: 1.10 (`abi_version()` returnerar 110; `vy_init` får `abi_minor` 10).
- Ingen ny capability, händelse eller opkod: ljud ur paketet och en ljudlista med plats, slingor och eko (SPEC bilaga M).

### Importer (3)

| Nr | Funktion | Wasm-typ | Grupp |
| --- | --- | --- | --- |
| 81 | `snd_open(id: i32) -> i32` | `(i32) -> i32` | ljud ur en QOA-fil i paketet (SPEC-M.2.1) |
| 82 | `snd_scene(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | ljudlistan: lyssnaren, ekot och rösterna (SPEC-M.3.1) |
| 83 | `res_ready(id: i32) -> i32` | `(i32) -> i32` | om en av paketets filer har kommit (SPEC-M.4.1) |

### Gränser

| Gräns | Värde | Regel |
| --- | --- | --- |
| `snd_scene`: det den läser | 40 byte och 64 per röst; fälten och deras värden står i tabellerna i M.3 | SPEC-M.3.1 |
| röster i en lista | 0–256; högst 64 hörs samtidigt | SPEC-M.3.2, SPEC-M.3.7 |
| listor mellan två frames | 8 | SPEC-M.3.2 |
| en slinga | minst 64 prover | SPEC-M.3.1 |
| ekots längd | 0–10000 ms | SPEC-M.3.1 |
| platser, riktningar och avstånd | belopp högst 1048576; `near` minst 0.015625 | SPEC-M.3.1 |
| levande ljud, med dem ur paketet | 256 | SPEC-M.2.2 |


# Del 19: En egen sajt på Railway

## En egen sajt för en Vy-sida: ett repo och Railway

För den som vill bygga en sida eller ett spel för Vy och få ut det på nätet, utan att installera något
på den egna datorn. Det enda som behövs är ett konto på GitHub och ett på Railway. En annan värd som
bygger en `Dockerfile` går lika bra.

Ett projekt som `vy-dev new` skriver, eller en kopia av [`mall/`](../mall), har allt i sig: sidan
(`src/lib.rs`, `manifest.json`), reglerna för den som bygger den (`CLAUDE.md`), och en `Dockerfile` som
hämtar Vy:s verktyg, bygger sidan, kontrollerar den och kör den som en sajt.

### Kom igång

1. **Repot.** Skapa ett tomt repo på GitHub och lägg innehållet i `mall/` i det. Bygger du med Claude
   räcker det att be om det, om din Claude kan skriva i repot (Claude Code på webben, eller Claude med
   GitHub kopplat):

   > Hämta mappen `mall/` ur https://github.com/hammandevab/vy till det här repot. Läs `CLAUDE.md` i
   > den, byt namn på sidan till `<namn>` och bygg sedan `<det du vill ha>`.

   Namnet står på två ställen: `name` i `Cargo.toml` och överallt där `min-sida` står i `Dockerfile`.

   **Ska det bli ett spel** tar du [`mall-spel/`](../mall-spel) i stället. Det är ett helt litet 3D-spel med rum
   för fyra, och Claude ändrar det till ditt. Där heter sidan `mitt-spel`, och namnet står i tre `Cargo.toml`,
   i `Dockerfile` och i `CLAUDE.md`.
2. **Railway.** *New Project → Deploy from GitHub repo*, och välj repot. Railway hittar `Dockerfile`
   själv. Första bygget tar längst tid, för då byggs Vy:s verktyg; de ligger sedan kvar i cachen.
3. **Adressen.** I tjänstens *Settings → Networking*: *Generate Domain*. Sidan finns på
   - `https://<adressen>/webb/<namn>` i en vanlig webbläsare, och
   - `vy://<adressen>/<namn>` i VyberWeb.
4. **Ändra.** Varje push till huvudgrenen bygger om och byter sidan. Går bygget inte igenom ligger den
   förra versionen kvar, och felet står i Railways bygglogg.

Inga variabler, ingen nyckel och ingen volym behövs för det här.

### Vad en sida får på en adress från Railway

Vy visar vem som har gett ut en sida genom en post i DNS för domänen (SPEC-7.4.5). På en adress som
slutar på `up.railway.app` kan ingen lägga en sådan post. VyberWeb visar därför sidan som "utgivaren är
inte bekräftad" (SPEC-7.4.7): den körs, och frågar innan den når sin egen server, men den får inte spara
något på besökarens dator.

Med en egen domän försvinner det.

1. Lägg till en **volym** på tjänsten, med valfri monteringsväg (till exempel `/data`). Vid nästa start
   skapar sajten utgivarens nyckel där (`vy/signing.key`) och behåller den.
2. Lägg till domänen i *Settings → Networking → Custom Domain*, och sätt variabeln `VY_HOST_NAME` till
   den.
3. I tjänstens logg står nu en rad för DNS, `_vy.<domänen>. IN TXT "v=vy1; k=…"`. Lägg in den hos den
   som har domänens DNS. Samma rad finns på `https://<domänen>/.well-known/vy-dns`.

**Behåll volymen.** Den som har besökt sidan en gång känner igen den på nyckeln (SPEC-7.4.4). Är den borta
ser alla som varit där förut sidan utan rättigheter, och det går inte att ta tillbaka. Vill du ha nyckeln
som en hemlighet hos värden i stället, sätt variabeln `VY_KEY` till 64 hextecken
(`openssl rand -hex 32`) och spara en kopia. Nyckeln hör aldrig hemma i repot; `.gitignore` och
`.dockerignore` håller `*.key` utanför.

### Besökarna loggar in med sitt Vy-ID

Det är på från början. En besökare trycker "Logga in", loggar in på `www.vyber.se` om den inte redan är
det, och kommer tillbaka inloggad. Du ställer inte in något, och sajten ger inga egna konton.

En sida kan också spara upp till 32 KiB per person på sajten, så att det följer med från dator till dator.
För det behövs en **volym**, som ovan. Utan den loggas besökarna ut när sajten startar om.

Vill du ta en annan tjänsts konton:

1. Sätt variabeln `VY_ID_TRUST` till raden på tjänstens `/.well-known/vy-id`, utan det första ordet:

   ```sh
   VY_ID_TRUST="www.vyber.se dac89a93feb5b5965d3e0c5d9629d3b85f88605f68eeb579fdd3ee1c7417f581"
   ```

2. `VY_ID_TRUST=nej` stänger av inloggningen helt.

Loggen säger då att sajten tar tjänstens konton. Hur sidan frågar och sparar står i
`docs/identitet/README.md`, "Det en sida sparar" och "Konton från en annan tjänst".

### Vad som händer i bygget

| Steg | Vad | Hur länge |
| --- | --- | --- |
| `verktyg` | hämtar Vy vid commiten i `ARG VY` och bygger `vy-dev` och webbvisningen | länge första gången, sedan ur cachen |
| `sida` | `vy-dev build`: bygger modulen, kontrollerar ABI:t och manifestet, provkör den mot tidsbudgeten | någon minut |
| det som körs | `vy-dev host`: signerar sidan med utgivarens nyckel, skriver in sajtens adress om sidan talar med sin egen server, och serverar den | direkt |

Har projektet en regelmodul i `room/` (spel med flera spelare, `docs/multiplayer/README.md`) bygger `vy-dev
build` den med, och sidan får sina rum. Så är det i det spel `vy-dev new <namn> --game` ger.

### En nyare Vy

SDK:t i mappen `vy/` och verktygen i `Dockerfile` (`ARG VY=…`) är samma commit. `vy-dev upgrade` byter
båda på en gång. En sida som behöver en ABI-version som ingen släppt klient har visas i webbläsaren, av
din egen sajts webbvisning, men i en släppt VyberWeb visas bara dess reservtext (SPEC-4.3.3).

### Prova på den egna datorn

Det behövs inte, men med Docker går det:

```sh
docker build -t min-sida . && docker run -p 8080:8080 min-sida
```

Sidan finns då på <http://localhost:8080/webb/min-sida>. Med Rust i stället för Docker är `vy-dev serve`
snabbare: den bygger om vid varje ändring (`docs/DEVELOPING.md`).
