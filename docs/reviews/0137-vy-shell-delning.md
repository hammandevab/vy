# Granskning 0137 – vy-shell-delning: sandlådan och meddelandena i egna lådor

Granskat: `b81e173` och `efd7419` på grenen `vy-shell-delning`, ovanpå `981985a` (granskning 0135).
Jag skrev inte koden och har inte ändrat i den.

**Dom.** Slå ihop när CI:s Windows-jobb är grönt. Flytten är ren. Två filer byter låda nästan
oförändrade, beteendet är detsamma och inga nya beroenden kommer in. vy-shell har nu 35 729 token
kvar under taket. Inget fynd blockerar. Det enda jag inte kunde bygga här är vy-shell för Windows
(fynd 4), och det gör CI.

**Vad ändrades.** Flikens sandlåda (`vy-shell/src/sandbox.rs`) blir lådan `vy-sandbox`.
Meddelandena mellan processerna (`vy-shell/src/ipc.rs`) blir lådan `vy-ipc`. vy-shell visar dem
under de gamla namnen (`vy_shell::sandbox`, `vy_shell::ipc`), så ingen annan kod behövde ändras.

**Spec-id som berörs.** SPEC-12.3.1 är skälet. Koden för SPEC-9.1.3 (sandlådan) och
SPEC-11.2.1–11.2.2 (meddelandena) flyttar oförändrad, och ett test för SPEC-9.3.2 byter fil.
SPEC.md, CLAUDE.md, `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.

**Risk.** Låg. Om flytten hade tappat något i sandlådan skulle en flik på Windows eller macOS sakna
ett lager. Sandlådan säger då själv "sandlåda: delvis". Jag hittade inget som saknas (se Bevis).

**Bevis.**

- **Ren flytt.** Git ser båda filerna som namnbyten. Jämfört med originalen skiljer sig sandlådan
  på två rader: `#![deny(missing_docs)]` (som vy-shell redan hade) och en dokumentrad.
  Meddelandena skiljer sig på samma attribut, på sju ställen där `crate::sandbox::Report` blir
  `vy_sandbox::Report`, och på sex testrader som flyttade. Ingen `cfg`, `extern`, `unsafe` eller
  synlighet är ändrad. Ingen `pub(crate)` fanns, så allt som vy-shell använde var redan `pub`.
- **Windows.** windows-sys har samma funktioner som förut, bara uppdelade. vy-sandbox tar de nio
  som sandlådan använder, och vy-shell behåller tre för `ShellExecuteW`. Tillsammans är det exakt
  den gamla listan. vy-sandbox ensam (`cargo tree` visar bara dess egna nio) går igenom clippy med
  `-D warnings` för `x86_64-pc-windows-gnu`, testerna inräknade. Jobbobjektet och
  AppContainer-starten exporteras under samma `cfg(windows)` som förut. vy-shell använder inte
  libc själv, så libc flyttar helt till vy-sandbox.
- **macOS.** vy-sandbox går igenom clippy med `-D warnings` för `x86_64-apple-darwin`. Jag la till
  målet bara för den körningen och tog bort det efteråt.
- **Cargo.lock** får bara de två nya lådorna, och i vy-shells rad ersätts `libc` av dem.
- **Det flyttade testet** prövar samma sak: samma `encode`, ett värde ett byte över
  `MAX_STATE_VALUE_BYTES`, och `decode` ska ge `None`. Det står nu i `storage.rs` eftersom vy-ipc
  inte når vy-shell.
- **Källtester.** `review_0114_the_note_is_true` läser sandlådan på den nya platsen och hittar
  `CreateAppContainerProfile(`. Inget annat test eller verktyg läser de gamla sökvägarna.
- **Token.** Testet räknar varje mapp under `crates/` för sig, över git-spårade filer, så de nya
  lådorna räknas automatiskt. vy-shell har 364 271 token (förut 399 173), vy-ipc 65 281 och
  vy-sandbox 57 014. Siffrorna går ihop. Tillsammans har de tre lådorna 399 550 token, alltså samma
  kod som förut plus två Cargo.toml och det flyttade testet.

**Grindar** (felsökningsbygge, två kärnor).

- fmt är rent. clippy `--workspace --all-targets -D warnings` är rent.
- vy-sandbox har 3 gröna tester och vy-ipc 6, samma antal som filerna hade. vy-shell `--lib` har
  122 gröna och 2 ignorerade sedan förut. vy-shells integrationstester är gröna: `sandbox` 2,
  `sandbox_off` 1, `bin` 1 och `cold_start` 1. Sandlådans prov körde med seccomp.
- vy-cli: `spec_12_3_1` 2, `shell_load` 4, `review_0114` 8 och `fuzz_regressions` 4, alla gröna.
  `spec_trace.py` täcker 302 av 302.
- `cargo check -p vy-shell --target x86_64-pc-windows-gnu` stannar redan på byggskriptet för
  `zstd-sys`, som behöver `x86_64-w64-mingw32-gcc`. Det finns inte här, så felet säger inget om
  ändringen.
- Inte kört:
  - hela arbetsytan
  - `spec_9_7_1_reproducible_build`, som bygger alla moduler två gånger. Ingen modul rörs. Testet
    avbröts en gång när sessionen tog slut, och jag tog bort dess kopia i `/tmp`.
  - modulgrinden och konformansen
  - release-binärens storlek, som CI:s `size`-jobb mäter. Med thin LTO och en kodenhet bör
    delningen inte synas där.

**Nya beroenden.** Inga externa. De två nya lådorna är interna, och libc och windows-sys fanns redan.

**Hotbild.** Oförändrad. Sandlådans kod och tester är desamma.

## Fynd

1. **CLAUDE.md nämner inte de nya lådorna** (blockerar inte). Listan under Struktur saknar
   vy-sandbox och vy-ipc, och vy-keys sedan tidigare. vy-audio fick sin rad i samma commit som
   flyttade ut den. Byggagenten lät bli med flit och lämnar raderna till ägaren (anteckningen,
   Kvar). Lägg till tre rader.
2. **Marginalen gäller vy-shell ensam** (blockerar inte, men bra att veta). Taket gäller per låda
   och hålls. Koden är ändå lika stor som förut. En ändring i fönstret, meddelandena och sandlådan
   på en gång är fortfarande 399 550 token. Det vanliga paret är ett nytt meddelande i vy-ipc och
   koden som tar emot det i vy-shell. Det är 386 044 token och ryms.
3. **Loggkontrollen ser inte de nya lådorna** (blockerar inte).
   `review_0114_the_log_lines_keep_their_prefix` letar efter rader som börjar med VyberWeb i
   `vy-shell/src`, `vy-audio/src` och `vy-render/src`. vy-sandbox och vy-ipc loggar inget i dag,
   så kontrollen missar inget nu. En rad som läggs till senare blir däremot inte prövad. Lägg till
   de två mapparna.
4. **vy-shell för Windows är inte byggt här** (blockerar inte; CI avgör). I stället har jag läst
   koden. vy-shells egen Windows-kod använder bara `ShellExecuteW` och `SW_SHOWNORMAL` ur
   windows-sys, och ur sandlådan `TabJob`, `StrictChild`, `spawn_strict` och `contain`. Allt finns
   och är `pub`. CI:s Windows-jobb kör `cargo test --workspace` och bygger både vy-shell och
   vy-sandbox. För macOS bygger CI inget på en PR (matrisen har bara Windows), så clippy-körningen
   ovan är det enda macOS-provet före en release.

**Rekommendation.** Merge när CI:s Windows-jobb är grönt. Fynd 1 och 3 är två små rättningar som
kan göras i ett eget commit.
