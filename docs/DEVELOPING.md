# Bygga en Vy-sida

En Vy-sida är en Rust-crate på `vy-sdk` som byggs till en WebAssembly-modul och beskrivs av ett
manifestutkast. Det finns två sätt att bygga en: **för hand**, med loopen bygg → kontrollera →
rendera → titta, och **med Studio**, där `vy-dev serve` kör Claude Code i projektet och sidan visas i
Vy medan den byggs. Båda börjar med `vy-dev new`.

## Förutsättningar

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

## Kom igång på Windows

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

## Kom igång på macOS och Linux

Här finns inget provbygge, och den senaste releasen är äldre än `vy-dev publish` och `vy-dev
handbook`. Till nästa release bygger du verktygen ur en checkout av repot (Rust och Git
behövs; `tools/build_release.sh` säger `vy-dev` vilken commit den är byggd av):

```sh
git clone https://github.com/hammandevab/vy && cd vy
tools/build_release.sh "$(rustc -vV | sed -n 's/^host: //p')" ~/vy-verktyg
```

Lägg sedan `export PATH="$HOME/vy-verktyg:$PATH"` i skalets startfil. Resten är som på Windows, med `/` i sökvägarna och `vy-shell` i stället för
`VyberWeb.exe`.

## Ett spel (ABI 1.10)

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

## För hand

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

## Publicera på vyber.se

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

## Bygga utan Rust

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

## Publicera på en egen värd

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

## Pröva inmatning och sparat tillstånd

En bild utan fönster: `vy-shell --screenshot bild.png --size 800x600 vy://localhost:8080/min-sida`
hämtar sidan som klienten gör och ritar den med adressfält och allt. Det är sidans första bild:
kommandot tar ingen inmatning, och sidan startar med tom lagring.

Inmatning och sparat tillstånd prövas utan fönster med konformansfall: en fil som säger vilka
händelser sidan får (Tab, text, tangenter, pekare, en ny start med den gamla lagringen) och en
bild och ett semantiskt träd att jämföra med. Hur filen ser ut och var den ska ligga står i
[`docs/SDK.md`](SDK.md), avsnitt 10. Fallen kör modulen, inte det signerade paketet från servern;
det finns ännu inget sätt att ge den riktiga klienten inmatning utan fönster. I fönstret sparas
det sidan lagt i sin lagring inom ett par sekunder och när fliken göms, laddas om eller stängs.

## Bygg med en assistent genom vyber.se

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

## Med en assistent i en chatt

Med kopplingen ovan läser assistenten handboken själv (`vy_handbook`). Utan den skriver
`vy-dev handbook --out BYGGHANDBOK.md` hela bygghandboken i en fil: hur man arbetar,
den här guiden, SDK:t, ABI-listningarna och rummen och Vy-ID. Lägg den i ett Claude-projekt, eller
ge den till en assistent i början av en chatt, och be om sidan eller spelet. Assistenten skriver
filerna och säger vilka kommandon du ska köra; utan Rust på datorn är det `vy-dev build --remote`
och `vy-dev publish --remote` (se "Bygga utan Rust"). Handboken för den senaste versionen ligger
också i repot, i `docs/BYGGHANDBOK.md`.

## Med Studio

```sh
cd min-sida
vy-dev serve                         # bygger, bevakar filerna, serverar sidan och Studio
```

Öppna `vy://localhost:8081/` i Vy. Skriv ett uppdrag ("gör en sida som visar dagens väder"), tryck
**Kör**. Agentens text och verktyg syns i Studio, byggloggen bredvid, och sidan under utveckling
öppnas från länken (`vy://localhost:8080/min-sida`). `vy-dev` bygger om när en fil sparas och efter
varje körning; **Kör** blir **Stoppa** medan agenten arbetar, **Bygg om** bygger direkt.

## Portar och origins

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

## Felsökning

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
