# Att släppa Vy

Hur en release byggs, vad den innehåller, hur vem som helst bygger om den och jämför (SPEC-9.7.1),
och vad ägaren behöver för att den ska vara signerad.

## Vad en release är

`.github/workflows/release.yml` körs för en tagg `v*` (eller manuellt med en version) och fäster vid
en GitHub Release:

| Fil | Innehåll |
| --- | --- |
| `vy-<version>-<mål>.zip` | `vy-cli`, `vy-dev`, `vy-publish`, `vy-serve`, `vy-shell`, `studio.vyp`, `LICENSE` och `LICENSE-SADIE-II` (Apache 2.0, för hörlursfiltren i klienten), för `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin` och `x86_64-pc-windows-msvc` |
| `vy-<version>-macos-app.zip` | `Vy.app`: klienten som Mac-program, för Apple Silicon och Intel i en binär (`tools/macos_app.sh`, `docs/MAC.md`) |
| `vy-site-<version>.zip` | den publika sajtens tjugofem paket (ett per utkast i `conformance/manifests/` utom Studio, som bara körs lokalt, och `kulle`, spelmallen; ett utkast för en ABI som ingen släppt klient har hoppas över, om det inte namnges i `VY_SITE_AHEAD`), `dev.key.pub` och `previews/` (`tools/publish_site.sh`) |
| `vy-conformance-<version>.zip` | konformanssviten för andra klienter (`tools/package_conformance.sh`, SPEC-12.1.2) |
| `SHA256SUMS` | SHA-256 för varje tillgång, i den form `sha256sum -c` läser: plattformszipparna och varje fil i dem, Mac-appens zip, sajt- och konformanszippen (innehållet täcks av zippens egen summa) och `BUILD.md` |
| `BUILD.md` | byggreceptet: commit, `SOURCE_DATE_EPOCH`, maskinerna och verktygskedjan per mål, kommandona, och `studio.vyp`:s paketidentitet per mål (ur `tools/BUILD.md.in`) |

## Reproducerbart bygge (SPEC-9.7.1)

**Vad som jämförs.** Samma commit byggd med `tools/build_release.sh <mål> <katalog>` på samma klass av
maskin (samma operativsystem och runner-avbild, samma verktygskedja ur `rust-toolchain.toml`) ger
samma byte för varje binär och för `LICENSE`, oavsett arbetskopians sökväg, användaren (och därmed
`CARGO_HOME`), tidszonen och tiden. Modulerna (`tools/build_modules.sh`) ger samma `.wasm` på samma
sätt. Mellan olika operativsystem jämförs ingenting: varje mål har sina egna binärer.

**Paket.** `studio.vyp` signeras med en engångsnyckel vid varje bygge, eftersom `vy-dev serve`
skriver in sin origin och sin nyckel och signerar om paketet med utvecklarens nyckel vid varje
start. Filen skiljer sig därför, men inte paketet: ett paket är reproducerbart när dess
*paketidentitet* (SPEC-4.1.2: SHA-256 över det kanoniska manifestet utan `sig`) är densamma, och
manifestet namnger modulens och varje resurs hash. `vy-publish inspect <paket>` skriver den som
`identity:`. Referenssidans paket signeras med `VY_KEY`; Ed25519-signaturer är deterministiska,
så med samma nyckel blir de, och `vy-site-<version>.zip`, samma byte.

**Signerade binärer.** En signatur (Windows Authenticode, macOS Developer ID) innehåller tid och
certifikat och är inte reproducerbar. `SHA256SUMS` har därför för ett signerat mål också den
osignerade binärens hash, under `vy-<version>-<mål>.unsigned/`; det är den ett ombygge jämförs med.

**Zip-filerna.** `tools/release_files.py zip` skriver posterna sorterade, med tiden
`SOURCE_DATE_EPOCH` (commitens tid), läge 0755 för binärerna och 0644 för resten, utan extra fält.
Komprimeringen är Pythons zlib, så zip-filens byte beror också på den; filerna i den gör det inte.
Det gäller alla tre sorterna: målzipparna, sajtzippen och konformanszippen
(`tools/package_conformance.sh`) skrivs av samma skrivare, så ingen av dem beror på byggarens
umask, klocka eller tidszon.

**Hur.** `tools/repro_env.sh`, som `build_release.sh` och `build_modules.sh` läser in, sätter:

- `CARGO_ENCODED_RUSTFLAGS`: de flaggor som redan fanns, sedan `--remap-path-prefix` för `CARGO_HOME`
  (`/cargo`; registrets källor står i panikplatser), `CARGO_TARGET_DIR` om den är satt (`/target`;
  byggskriptens utdata) och arbetskopian (`/vy`). Cargo hashar inte RUSTFLAGS in i `-C metadata`,
  så flaggorna gör inte bygget sökvägsberoende. `-Ztrim-paths` är inte stabilt i cargo 1.97.
- `CFLAGS`: `-ffile-prefix-map` för samma sökvägar, för C-koden i ring och zstd-sys (`__FILE__`),
  utom under MSVC, där `build_release.sh` i stället länkar med `/Brepro` (MSVC:s länkare skriver
  annars tiden i PE-huvudet).
- `SOURCE_DATE_EPOCH`: commitens tid, om den inte redan är satt.
- `VY_BUILD_COMMIT`: commitens hela id, om den inte redan är satt. Klienten läser den när den
  kompileras och visar de tolv första tecknen bredvid sin version i devtools ("Bildtid"), och
  `vy-dev new` skriver den i ett nytt projekt (`vy/LAS-MIG.md` och `ARG VY` i `Dockerfile`). Samma commit ger samma värde i
  varje git-arbetskopia. Utanför en git-arbetskopia (ett källarkiv) blir den tom, och klienten och
  `vy-dev` blir då inte samma byte som releasen: sätt den själv ur `commit` i `BUILD.md`.
- `MSYS2_ENV_CONV_EXCL`: `CARGO_ENCODED_RUSTFLAGS` och `CFLAGS`, efter det som redan stod där. Git
  Bash på Windows skriver annars om det som ser ut som en POSIX-sökväg i miljön till ett nativt
  program: `/Brepro` och ommappningens mål `/vy`, `/cargo` och `/target` skulle bli sökvägar under
  Gits egen katalog.

Modulerna behöver en sak till: varje modul är en egen cargo-arbetsyta, och för sökvägsberoenden
utanför arbetsytan (`crates/vy-sdk`, `crates/vy-abi`) hashar cargo den absoluta sökvägen in i
`-C metadata`, som bestämmer ordningen på SDK:ns funktioner i modulen. `tools/repro_rustc.rs` är
därför `RUSTC_WRAPPER` i `build_modules.sh` och ger det värdet av cratens namn, version, typer,
mål och funktioner.

**Prov.** `spec_9_7_1_reproducible_build` (i `cargo test`) bygger modulerna i två kopior av
arbetsträdet på olika djup och jämför alla `.wasm` byte för byte och alla paketidentiteter. CI:s
jobb `repro` bygger hela releasen två gånger med `build_release.sh`, i två git-worktrees på olika
sökvägar, med två `CARGO_HOME` och två tidszoner, och jämför SHA-256. Jobbet är grind på alla tre
plattformarna sedan 2026-11-14, då Windows och macOS gick igenom första gången (macOS efter att
länkningen fått `-Wl,-S`, se `tools/build_release.sh`).

**Bygga om en release.** `BUILD.md` i releasen har kommandona; i korthet:

```sh
git checkout v<version>
export SOURCE_DATE_EPOCH=<ur BUILD.md>
tools/build_release.sh <mål> stage
python3 tools/release_files.py sums vy-<version>-<mål> stage/vy-* stage/LICENSE   # jämför med SHA256SUMS
stage/vy-publish inspect stage/studio.vyp                                          # identity: som i BUILD.md
```

## Släppa en version

**Först: är ABI:t fryst?** En release är det som gör en import eller opkod omöjlig att ta
tillbaka (SPEC-5.3.5, SPEC-D.1.2). Så länge statusraden överst i `SPEC.md` säger att en
ABI-version är "under arbete" släpps ingen klient: bilagan fryses först, genom ett `spec:`-commit
på ägarens beslut som ändrar statusraden. Jobbet `version` i `release.yml` vägrar annars; en
generalrepetition (`dry_run`) bygger ändå, med en varning. I dag är ingen version under
arbete: ABI 1.0 till 1.10 är frysta; 1.1 släpptes med v0.4.0
(`docs/notes/frysning-1.1.md`), 1.2 med v0.5.0 (`docs/notes/frysning-1.2.md`), 1.3 med v0.6.0
(`docs/notes/frysning-1.3.md`), 1.4 med v0.7.0 (`docs/notes/frysning-1.4.md`), 1.5 med v0.8.0
(`docs/notes/frysning-1.5.md`) och 1.6 till 1.10 med v0.9.0 (`docs/notes/frysning-1.6-1.10.md`). En sida som kräver en version som ingen släppt klient har kan ligga
på den publika servern före sin release (`VY_SITE_AHEAD` i `Dockerfile`), som Arena och Brev gjorde
före v0.9.0. Med releasen som bär versionen tas namnet bort där, versionen läggs till i
`released` i `tools/publish_site.sh`, och meningen "ingen sådan klient är släppt än" stryks ur
sidans reservtext (`conformance/manifests/<sida>.json`). Medan en
version är under arbete finns provbyggen att hämta som artefakter i Actions, med namn som säger
att ABI:t inte är fryst: `vy-macos-app-ofryst-abi` (`macos-app.yml`) och
`vy-windows-prov-ofryst-abi` (`windows-prov.yml`, klienten och några sidor med var sin `.cmd` som
öppnar sidan och säger om grafikkortet ritade den, och verktygen för den som bygger sidor:
`vy-dev.exe`, `vy-cli.exe`, `vy-publish.exe` och `studio.vyp`, där `vy-dev.exe` lägger
provbyggets SDK i ett nytt projekt); annars heter de `vy-macos-app` och
`vy-windows-prov`. Det för macOS byggs för hand eller när paketeringen ändras, det för Windows
vid varje ändring på main, och artefakterna finns kvar i 14 dagar: de syns för den som är inloggad
på GitHub, eftersom repot är publikt. Windowsbygget från main läggs dessutom ut för vem som helst
som förhandsversionen `provbygge` på release-sidan (`VyberWeb-Windows-provbygge.zip`, och samma fil under det gamla namnet `Vy-Windows-provbygge.zip`; jobbet `publicera`
i `windows-prov.yml`, ägarens ja den 14 december 2026), så att vänner kan spela Arena från servern
utan att logga in. Den görs en gång; vid varje bygge byts zip-filen och texten, som säger vilken
commit det är. Den är märkt som förhandsversion och aldrig som den senaste, och rör varken
`release.yml` eller taggarna `v*`.

1. Sätt `version` under `[workspace.package]` i `Cargo.toml` till den nya versionen och kör grindarna
   (låsfilerna följer med: `Cargo.lock` och `modules/*/Cargo.lock`, som `build_modules.sh` läser
   med `--locked`, och `tools/koncept3d/prov/Cargo.lock`, som arbetsflödet `koncept3d` läser så:
   `cargo update -p vy-abi -p vy-dl -p vy-render --offline` i den mappen).
2. Commit och pusha. Kör sedan `release` manuellt med versionen och `dry_run` ikryssat: en
   generalrepetition som bygger alla tre målen, mäter klienten mot taket på 30 000 000 byte,
   signerar om hemligheterna finns och skriver `SHA256SUMS` och `BUILD.md` (artefakten `vy-sums`),
   men hoppar över jobbet `release`, så ingen tagg och ingen release skapas.
3. När repetitionen är grön: tagga `v<version>` och pusha taggen (eller kör `release` manuellt
   med versionen, utan `dry_run`). Jobbet `version` stoppar releasen om taggen och arbetsytans
   version inte är samma.

Vad ett nytt projekt bygger mot: SDK:t som `vy-dev` byggdes med. Det ligger i verktyget (`crates/vy-dev/build.rs`) och
skrivs till projektets `vy/`, så att projektet bygger mot SDK:t i det bygge vars `vy-dev` skapade det, en release eller
ett provbygge, och inte mot main. `vy/LAS-MIG.md` och `ARG VY` i `Dockerfile` säger commiten (`VY_BUILD_COMMIT`). Jobbet
`smoke` prövar det sist i varje körning. En `vy-dev` byggd ur ett källarkiv utan git vet inte sin commit och skriver i
stället taggen för sin version, som därför måste finnas.

## Storlek (SPEC-12.3.1)

`release.yml` skriver varje fils storlek i loggen och klientens (`vy-shell`) i körningens
sammanfattning, per plattform, och stoppar releasen om klienten är över 30 000 000 byte. CI:s jobb
`size` prövar samma sak på Linux för varje ändring (`spec_12_3_1_size_budget` i release).

## Kodsignering

Utan signatur varnar Windows SmartScreen för `vy-shell.exe` och macOS Gatekeeper vägrar starta en
nedladdad binär utan att användaren går via Systeminställningar. `release.yml` signerar när
secrets finns och hoppar annars över med en notis; jobbet är grönt i båda fallen. Är bara några av
ett sätts secrets satta blir det en varning och ingen signering.

### Windows

**Rekommenderat: Azure Artifact Signing** (hette Trusted Signing). Microsoft anger "ungefär 9,99
USD/månad" för nivån Basic, som rymmer 5 000 signaturer i månaden (Premium: 100 000; priset visas
inte på prissidan utan JavaScript, kontrollera aktuellt pris). Tjänsten säljs till organisationer i
USA, Kanada, EU och Storbritannien; enskilda utvecklare bara i USA och Kanada, så från Sverige är
det en organisation (bolaget) som registrerar sig. Microsoft validerar identiteten först, räkna med
några arbetsdagar. Äldre riktlinjer krävde tre års verifierbar historik för en organisation;
kontrollera om det gäller när ansökan görs. Källa: Microsoft Learn, *Code signing options for
Windows app developers*, uppdaterad 2026-08-29.

Vad ägaren gör:

1. Ett Azure-abonnemang (betala per användning) och resursleverantören `Microsoft.CodeSigning`.
2. Ett Artifact Signing-konto i en region, t.ex. North Europe; kontots *endpoint* är en adress av
   formen `https://neu.codesigning.azure.net/`.
3. Identitetsvalidering för organisationen (*Public Trust*), sedan en certifikatprofil av typen
   Public Trust.
4. En appregistrering i Entra ID med en klienthemlighet, och rollen *Certificate Profile Signer*
   (Artifact/Trusted Signing) för appen på kontot eller profilen.
5. Repots secrets: `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`,
   `AZURE_SIGNING_ENDPOINT` (endpoint-adressen), `AZURE_SIGNING_ACCOUNT` (kontots namn),
   `AZURE_SIGNING_PROFILE` (profilens namn).

Steget är `azure/artifact-signing-action` v2.0.0 (pinnat på commit), som kör signtool med
Microsofts signeringsklient över varje `.exe`, SHA-256 och tidsstämpel från
`http://timestamp.acs.microsoft.com`; därefter `signtool verify /pa`.

**Alternativ: ett certifikat som PFX.** `WINDOWS_PFX_BASE64` (filen i base64) och
`WINDOWS_PFX_PASSWORD`; tidsstämpeln från repovariabeln `WINDOWS_TIMESTAMP_URL`, annars
`http://timestamp.digicert.com`. Ett OV-certifikat kostar enligt samma källa 150–300 USD/år, men
sedan juni 2023 måste nyckeln ligga i en HSM eller hårdvarutoken, så ett nytt publikt certifikat går
sällan att lägga som fil i CI; vägen är till för ett äldre certifikat eller en egen CA. EV-certifikat
(400+ USD/år) ger inte längre något försprång i SmartScreen. Öppen källkod kan få gratis signering
genom SignPath Foundation (egen integration, inte inkopplad här).

SmartScreen bygger rykte över tid även för signerade binärer; samma signeringsidentitet release
efter release hjälper.

### macOS

**Apple Developer Program**, 99 USD per medlemsår, i lokal valuta där den finns (kontrollera
aktuellt pris i kronor vid registreringen). Developer ID-certifikat och notarisering ingår. En
organisation behöver vara en juridisk person med ett D-U-N-S-nummer, en fungerande webbplats på
en egen domän och en e-postadress på den domänen, och den som registrerar måste få binda
organisationen; en enskild person registrerar sig med sitt juridiska namn, som då visas som
utgivare. Källa: developer.apple.com, *Membership Details* och *Enrollment*.

Vad ägaren gör:

1. Registrera organisationen i Apple Developer Program.
2. Skapa ett certifikat av typen *Developer ID Application* (kontoinnehavaren gör det), exportera
   det med nyckeln som `.p12` med ett lösenord.
3. Skapa en API-nyckel för App Store Connect (*Users and Access → Integrations*, en teamnyckel med
   rollen Developer), ladda ned `AuthKey_<id>.p8` och notera nyckel-id och issuer-id.
4. Repots secrets: `APPLE_CERTIFICATE_P12_BASE64` (`base64 -i cert.p12`),
   `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` (t.ex. `Developer ID Application: Namn
   (TEAMID)`), `APPLE_API_KEY_P8_BASE64` (`base64 -i AuthKey_<id>.p8`), `APPLE_API_KEY_ID`,
   `APPLE_API_ISSUER_ID`.

Steget lägger certifikatet i en tillfällig nyckelring, signerar varje binär med `codesign
--options runtime --timestamp` (härdad körmiljö, som notariseringen kräver), skickar en zip med
binärerna till `xcrun notarytool submit --wait` och stoppar om svaret inte är `Accepted` (loggen
skrivs då ut). `vy-shell`, `vy-cli`, `vy-dev` och `vy-publish` kör wasmtime, som gör kompilerad kod
körbar med `mprotect` utan `MAP_JIT`; de får därför rättigheten
`com.apple.security.cs.allow-unsigned-executable-memory` ur `tools/macos-entitlements.plist`.
`vy-serve` signeras utan. En fristående binär kan inte bära en häftad notariseringsbiljett;
Gatekeeper slår upp den på nätet vid första start.

`Vy.app` (`vy-<version>-macos-app.zip`, se `docs/MAC.md`) görs i samma jobb av klienten för
Apple Silicon och klienten för Intel, den senare byggd med `tools/build_release.sh
x86_64-apple-darwin <katalog> client`. Utan Apples secrets får appen en ad hoc-signatur, och
Gatekeeper frågar vid första starten. Med dem signeras appen med samma identitet, notariseras
tillsammans med binärerna och får sin biljett häftad (`xcrun stapler`). Appens zip har sin egen
rad i `SHA256SUMS`; den universella binären i appen är inte byte för byte de två binärerna
(`lipo` lägger ihop dem och signaturen skrivs om), så ett ombygge jämförs mot binärerna i
`vy-<version>-aarch64-apple-darwin.zip`, inte mot appen.

**Inget av signeringsstegen är kört**: det finns inga secrets här och ingen Windows- eller
macOS-maskin. Första releasen med secrets är provet; `codesign --verify` och `signtool verify` i
jobbet fäller den om något är fel.

### Reproducerbarhet och signatur

Signaturen ändrar binären. `SHA256SUMS` har därför för ett signerat mål både de levererade filerna
(`vy-<version>-<mål>/…`) och de osignerade (`vy-<version>-<mål>.unsigned/…`), och ett ombygge
jämförs med de senare. `BUILD.md` säger per mål om binärerna är signerade och hur.

## Vad första sidan visar

En sajt visar alla sina sidor på den första. Med filen `flagships.json` i mappen som `vy-serve` visar (`VY_DIR`, `/srv` i
den publika serverns bild) och en bild för vart och ett i `previews/` kommer något annat överst:

```json
{
  "flagships": [
    { "name": "Mitt spel", "line": "En mening om det.", "image": "mitt-spel",
      "browser": "https://spelet.exempel.se/webb/mitt-spel", "address": "vy://spelet.exempel.se/mitt-spel" }
  ],
  "pages": ["en-av-sajtens-sidor"]
}
```

`image` är `previews/mitt-spel.webp`, gärna 1 440 × 900 punkter. Spelet får ligga på en annan server. `pages` är de av
sajtens egna sidor som kommer efter, och listan med alla flyttar till `/exempel`. www.vyber.se har sin
i `sajt/`, och `Dockerfile` kopierar den. En post som inte är hel lämnas ut, och servern säger det i sin logg.
