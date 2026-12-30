# Vy

En klient för ett nytt innehållsformat: sidor är WebAssembly-moduler som ritar sig själva via ett
minimalt värd-API, hämtas över HTTPS med `vy://`-adresser och körs i en sandbox. Ingen HTML, ingen
CSS, ingen JavaScript-motor.

- `SPEC.md` – specifikationen, numrerad. Det är källkoden.
- `CLAUDE.md` – arbetsbeskrivning för agenterna som bygger klienten.
- `crates/` – klienten i Rust. `modules/` – referensmoduler. `conformance/` – guldbilder.

## Bygg något eget

Ingen behöver fråga om lov, och ingen nyckel eller ägare behövs för att börja.

| Du vill | Gör så här |
| --- | --- |
| ha en sida eller ett spel på nätet utan att installera något | lägg [`mall/`](mall), eller [`mall-spel/`](mall-spel) för ett spel, i ett eget repo och låt Railway bygga det: [docs/RAILWAY.md](docs/RAILWAY.md) |
| bygga på din egen dator | [docs/DEVELOPING.md](docs/DEVELOPING.md) |
| bygga med en assistent, till exempel Claude | ge den handboken: [docs/BYGGHANDBOK-NY.md](docs/BYGGHANDBOK-NY.md) för en egen sajt, med allt som finns, eller [docs/BYGGHANDBOK.md](docs/BYGGHANDBOK.md) för det som är låst |
| göra ett 3D-spel | [docs/3d-lager/MOTORN.md](docs/3d-lager/MOTORN.md), och [docs/3d-lager/SPEL.md](docs/3d-lager/SPEL.md) |

Att publicera på vyber.se utan en egen sajt är byggt men inte påslaget än.

## Status: v0.9.0

Den senaste släppta VyberWeb är v0.7.0, som visar sidor för ABI 1.0–1.4. v0.9.0, med ABI 1.5–1.10, är nästa.
Provbygget för Windows har allt. Webbvisningen på en sajt har
det mesta: inte Brev eller urklipp, och en sida når där bara sin egen sajt.

Klienten (`vy-shell`) hämtar signerade sidor över `vy://`, kör varje flik i en egen sandlådad
process och ritar med OpenGL i fönstret på Windows och Linux (mjukvara på macOS, och som
referens och reserv överallt). På Mac är klienten programmet `Vy.app`, för Apple Silicon och
Intel (`docs/MAC.md`). ABI 1.0 till 1.10 är frysta. 1.1 lägger till sprites (`dl_sprite`: en del
av en bild till en rektangel, med spegling) och ett 3D-lager (modeller, en scen, ljus, skuggor och
dimma), och finns i klienten från v0.4.0 (`docs/notes/frysning-1.1.md`). 1.2 lägger till
muslåsning: en sida kan efter ett klick låsa och dölja pekaren och få musens rörelse, och Escape
släpper alltid (`docs/notes/frysning-1.2.md`, från v0.5.0). 1.3 lägger till ljud, som en sida
själv räknar fram och spelar efter ett klick, och ger sidan tangenterna med Ctrl medan musen är
låst (`docs/notes/frysning-1.3.md`, från v0.6.0). 1.4 lägger till identitet: en sida kan be
klienten intyga för sidans server vem användaren är, efter användarens ja
(`docs/notes/frysning-1.4.md`, från v0.7.0). 1.5 lägger till ljus och glas i 3D-lagret: en bild i
linjärt ljus med glöd och tonkurva, punktljus och genomskinliga eller lysande ytor
(`docs/notes/frysning-1.5.md`, från v0.9.0; v0.8.0 släpptes aldrig). 1.6 till 1.10 kom på en gång, med v0.9.0: 3D-lagret i
full skala (figurer med skelett, tusentals saker, skugga i vrår, vatten, väder och tecknat ljus), handkontroll,
ljud med plats och musik i lager, och Brev med förseglad text (`docs/notes/frysning-1.6-1.10.md`).
Under `modules/` finns tjugosju sidor på `vy-sdk`: referenssidorna, Studio, sajtens egna och de större
(`docs/EXEMPEL.md`), bland dem Kullen, ett litet spel som också finns som mallen man börjar sitt eget från, Brev och
Arena, ett lagspel i förstaperson för upp till tio, med köp, sju vapen och tre banor, som räknas i
ett rum på servern (`docs/multiplayer/README.md`; den publika servern ligger på `www.vyber.se` med nyckeln i DNS,
och från en adress utan nyckel i DNS frågar klienten först om sidan får nå sin server, SPEC-7.4.7);
`conformance` jämför 254 fall mot guldbilderna och håller varje frame till budgeten. `vy-dev` skapar, bygger och serverar ett sidprojekt, med Studio för
att låta Claude Code bygga sidan (`docs/DEVELOPING.md`); `docs/SDK.md` är guiden till SDK:t.
En release byggs reproducerbart med kontrollsummor och byggrecept (`docs/RELEASING.md`).
Vad v0.4.1 har som v0.4.0 saknar, och vad som inte är prövat: `docs/notes/v0.4.1.md`
(och `docs/notes/v0.4.0.md` för steget före).

Öppet (se `CLAUDE.md`, milstolparna, och `docs/notes/m5-slut.md`):

- SPEC-13.2.1 och SPEC-13.1.1 mäts på en riktig dator med GPU.
- GL-vägen är körd på ett enda riktigt grafikkort, ägarens RTX 2080 Ti: där ritade shadern sprites
  och fyllde polygoner som referensen (`docs/notes/abi-1.1.md`), 3D-provet, som står utanför
  klienten, ritade facit (`docs/3d-lager/README.md`), och ägaren såg Hopp 3D:s värld i provbygget
  för Windows (`docs/notes/3d-lager.md`). I grindarna prövas klientens väg för 3D-lagret på en
  grafikdrivrutin i mjukvara. Inget kort från AMD eller Intel och ingen inbyggd grafik är
  prövad. Shadern prövar sig själv vid start och klienten går tillbaka till processorn om den
  inte ger referensens byte (`docs/notes/gpu-fyllning.md`).
- På Mac ritar klienten utan grafikkort, och ett tungt 3D-lager lämnas då bort (SPEC-11.3.4):
  Hopp 3D:s värld visas inte där.
- Ljud (ABI 1.3) hörs på Windows och, där ALSA finns, på Linux. På Mac är klienten tyst: sidorna
  fungerar, men det de spelar hörs inte. Ljudet är hört av en människa på en enda dator, ägarens,
  i ett provbygge för Windows (`docs/notes/v0.6.0.md`).
- Första kompileringen av en sida tar längre än SPEC-13.1.4 ger; cachen gör återbesöken gratis.
- Prestandagrinden (5 %, SPEC-12.2.3) håller bara på en och samma maskin; CI rapporterar utan
  att fälla.
- En sidas lagring skrivs utan `fsync` och på huvudtråden (SPEC-9.5.4): en avbruten process
  förlorar högst väntetiden, ett strömavbrott kan ta mer.
- Releasens Linux-binärer byggs på GitHubs avbild, inte i en container pinnad på digest.
- En panik när en sidas display list ritas stoppar sidan (CPU-vägen) eller lämnar GL-vägen, inte
  klienten. Det gäller inte kromet: sidans titel, reservtext, länkmål och, med devtools öppet,
  logg och träd ritas av klienten utan sådant skydd. En tappad GL-kontext märks bara där
  drivrutinen säger till.
- SDK:ts allokator letar bland de stora fria blocken när en sida begär mer än 1 008 byte: en
  sida med tusentals stora hål av olika storlek betalar för det (granskning 0019:1). Mindre
  block kostar lika mycket hur många hål högen än har.
- Den externa sandlådegranskningen återstår, och Windows och macOS är byggda och testade i CI
  men inte körda för hand i varje del. På Mac startar CI appen och fotograferar fönstret
  (`docs/MAC.md` säger vad det visar och vad det inte visar); ingen människa har använt den.

```sh
tools/build_modules.sh                 # modules/* -> target/wasm/*.wasm (före cargo test)
cargo test --workspace                 # gröna tester
cargo test --workspace -- --ignored    # backloggen
python3 tools/spec_trace.py            # spårning spec -> test
cargo run -p vy-cli -- check-abi target/wasm/form.wasm
cargo run -p vy-cli -- render target/wasm/form.wasm --out form.png --size 800x600 --grant ime \
    --dump-semantic form.json
cargo run -p vy-cli -- conformance     # pixeldiff <= 0,1 % mot guldbilderna
cargo run -p vy-publish -- keygen --out dev.key
cargo run -p vy-publish -- build --manifest conformance/manifests/hello.json \
    --module target/wasm/hello.wasm --key dev.key --out hello.vyp   # signerat paket (M3)
cargo run -p vy-serve -- --dir . --public-key dev.key.pub           # vy://localhost:8080/hello
```

Byggnoteringar (beroenden, approximationer, spec-frågor): `docs/BUILD-NOTES.md`; spårens
noteringar under `docs/notes/`; granskningarna under `docs/reviews/`.
SDK-dokumentation med exempel: `docs/SDK.md` och `crates/vy-sdk/README.md`.

Licens: MIT.
