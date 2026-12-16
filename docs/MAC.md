# Vy på Mac

Klienten finns som ett vanligt Mac-program, `Vy.app`. Det är samma `vy-shell` som på Windows och
Linux, för både Apple Silicon och Intel i en och samma app, och kräver macOS 11 eller senare.

## Hämta och starta

1. Hämta `vy-<version>-macos-app.zip` från releasen och packa upp den. (Arbetsflödet
   `macos-app` på GitHub lägger också appen som artefakt, byggd från `main`. Det är ett
   provbygge och ingen release. Heter artefakten `vy-macos-app-ofryst-abi` bär appen en
   ABI-version som inte är fryst: sidor gjorda för den kan sluta gå i nästa bygge. I dag är
   ingen version under arbete, och artefakten heter `vy-macos-app`.)
2. Dra `Vy.app` till mappen Program.
3. Första starten frågar macOS om lov, eftersom appen inte är signerad med ett Developer ID
   (se nedan). På macOS 15 och senare: öppna appen, stäng varningen, gå till
   **Systeminställningar → Integritet och säkerhet** och välj **Öppna ändå** längst ned. På äldre
   macOS: högerklicka på appen och välj **Öppna**. Det behövs en gång.

   I Terminal gör den här raden samma sak:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Vy.app
   ```

Skriv sedan en adress i adressfältet, till exempel `vy://vy-production-d83b.up.railway.app/hopp`.
Från Terminal går det att ge adressen direkt:

```sh
open -n -a Vy --args vy://vy-production-d83b.up.railway.app/hopp
```

(`-n` startar en ny Vy: en Vy som redan är i gång tar inte emot adressen den vägen.)

## Bra att veta

- **Kortkommandon.** Cmd gör det Ctrl gör på Windows och Linux: Cmd+L till adressfältet, Cmd+T ny
  flik, Cmd+W stänger fliken, Cmd+C och Cmd+V kopierar och klistrar in.
- **Ritning.** På Mac ritar klienten med mjukvara (samma rasterisering som är formatets referens),
  inte med OpenGL som på Windows och Linux. Ett 3D-lager (ABI 1.1) ritas därför bara när det är
  lätt (SPEC-11.3.4). Hopp 3D:s och Tassars världar är tyngre än så: där visas sidans rader och
  knappar utan världen, och adressfältet säger "3D: behöver grafikkort".
- **Var saker sparas.** `~/Library/Application Support/vy`: pinnade nycklar, sidors lagring,
  beviljade rättigheter och kompileringscachen. Ta bort mappen för att börja om från början.
- **`vy://`-länkar i en webbläsare öppnar inte appen.** Appen anmäler inget adresschema, eftersom
  klienten inte tar emot en adress den vägen än. Kopiera adressen till adressfältet.
- **Signering.** Appen har en ad hoc-signatur: den håller ihop paketet och är vad en Apple
  Silicon-Mac kräver för att alls köra ett program, men den säger inget om vem som gjort det.
  Därav frågan vid första starten. Med ett Developer ID och notarisering försvinner den; det
  kräver ägarens Apple-konto (`docs/RELEASING.md`).
- **Storlek.** Appen är 35 MB eftersom den innehåller klienten två gånger: 15,7 MB för Apple
  Silicon och 19,4 MB för Intel. Var och en ligger under taket i SPEC-12.3.1 (25 MB då, 30 MB sedan den 16 december 2026).

## Vad som är prövat

Ingen i projektet har en Mac. Det som är prövat är det GitHubs Mac-maskiner kan visa, i
arbetsflödet `macos-app` (`.github/workflows/macos-app.yml`):

| | Apple Silicon (macOS 26) | Intel (macOS 15) |
| --- | --- | --- |
| Appen startar genom LaunchServices, som vid ett dubbelklick | ja | ja |
| Fönstret visas och sidan ritas (skärmbild) | ja | ja |
| Flikens sandlådade process startar och lever | ja | ja |
| En sida från en `vy://`-adress och från en paketfil | ja | paketfil |
| Animering: två skärmbilder med två sekunder emellan skiljer sig | ja | ja |
| Tangenter når sidan: ett skript trycker mellanslag och W, spelet Hopp startar och figuren springer | ja | ja |
| Klienten avslutas när den blir ombedd | ja | ja |
| Intel-halvan under Rosetta, utan fönster | ja | |

Dessutom kör CI:s vanliga Mac-jobb alla tester och hela konformanssviten på Apple Silicon.

**Inte prövat:** första starten efter en hämtning (stegen under "Hämta och starta" bygger på
hur Gatekeeper fungerar, inte på en körning: CI:s app är byggd på samma maskin och bär ingen
karantänmärkning), macOS 11–14 (appen har gått på 15.7 och 26.7; 11.0 är det lägsta binärerna
anger), musen i fönstret, tangenter utöver dem i tabellen (kortkommandon med Cmd,
text i fält), en riktig skärm med Retina-upplösning, pekplatta och rullning med tröghet, IME,
urklipp mot andra program, VoiceOver, flera skärmar, och hur det känns. Vad körningarna visade
står i `docs/notes/mac-app.md`.

## Bygga själv

På en Mac med Rust (se `rust-toolchain.toml`):

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin -p vy-shell
cargo build --release --locked --target x86_64-apple-darwin -p vy-shell
tools/macos_app.sh dist 0.3.0 \
  target/aarch64-apple-darwin/release/vy-shell \
  target/x86_64-apple-darwin/release/vy-shell
open dist/Vy.app
```

Med en enda binär blir appen för bara den arkitekturen. `tools/macos_smoke.sh` startar appen på en
sida och sparar skärmbilder, som CI gör.
