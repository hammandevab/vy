# PR #173 – Låsfilen för 3D-provet, och ett steg som ser gamla låsfiler

Granskad commit: **e276bac5**, mot f1722901.

**Vad ändrades.** `tools/koncept3d/prov/Cargo.lock` får med `vy-pace`, som `vy-render` beror på sedan 208ade91. Ett nytt
skript, `tools/locks.sh`, prövar varje incheckad låsfil med `cargo metadata --locked`, och jobbet `gates` kör det.

**Spec-id som berörs.** Inga.

**Risk.** Liten. Ingen kod i klienten ändras. Är skriptet fel stoppar det en PR i onödan, eller släpper igenom en gammal låsfil.

**Fynd.**
1. *Litet, bör rättas:* steget ligger för sent för rotens `Cargo.lock`. `cargo clippy --workspace` körs först, utan
   `--locked`, och skriver om en gammal låsfil, så att skriptet sedan är grönt. Visat med `cargo check -p vy-abi`: före sade
   skriptet `stale: Cargo.lock`, efter var det grönt. Jobbet `size` bygger med `--locked` och bör fånga felet ändå.
   Flytta steget till före "Lint"; då kommer svaret också efter sekunder i stället för efter alla tester.
2. *Litet:* kan `git ls-files` inte köras blir skriptet grönt utan att ha prövat något (visat med ett trasigt `GIT_DIR`:
   slutkod 0). I CI finns utcheckningen, så det händer knappast där. Ett krav på minst en fil räcker.
3. *Petitess:* alla fel kallas `stale`, också när nätet saknas. Cargos eget fel står på raderna ovanför.
4. *Petitess:* kommentaren i `ci.yml` stämmer inte för modulerna: `tools/build_modules.sh` bygger dem redan med `--locked` i
   samma jobb, och `tools/webb-prov` byggs så längre ner. Det nya skyddet gäller i praktiken 3D-provet.

**Bevis, visat i en kopia av repot.**
- Skriptet är grönt på e276bac5 och prövar alla 29 låsfiler: 1,7 s med fylld cache, 4,8 s med tom (612 MB hämtat).
- Med basens låsfil blir det rött och namnger `tools/koncept3d/prov/Cargo.lock`. Med tre gamla låsfiler samtidigt (roten,
  `modules/hello`, `tools/webb-prov`) namnges alla tre.
- Det lämnar inga ändrade eller nya filer, vare sig grönt eller rött.
- Låt cargo rätta basens låsfil, och resultatet är byte för byte PR:ens fil. Inga andra versioner ändras.
- Felet var verkligt: `koncept3d` är rött på main för 5d83a6fe och 49cd533e, och loggarna säger att låsfilen är gammal.

**Bara läst.** Steget ligger efter att Rust installerats och har nät. Skriptet är körbart i git. Testerna som läser `ci.yml`
(`release.rs`, `review_0113.rs`) ser på rättigheter, nålade actions och en storleksgräns, som ändringen inte rör.

**Inte prövat.** Att 3D-provet bygger och går igenom clippy med den nya låsfilen; det visar `koncept3d` först på main. PR:ens
CI var inte klar när sidan skrevs. Testsviten kördes inte.

**Nya beroenden.** Inga utifrån. `vy-pace` är vår egen låda.

**Hotbild.** Oförändrad. Skriptet hämtar bara det låsfilerna redan namnger.

**Rekommendation.** Merge, helst med steget flyttat till före "Lint" (fynd 1). Resten kan vänta.

## Uppföljning (byggaren)

- **Steget i CI** ligger nu före det som kan skriva om en låsfil, och kommentaren säger att det gäller sidoverktygen.
- **Skriptet** stannar när git inte ger några låsfiler, och kallar inte längre varje fel från cargo för en gammal låsfil.
- **3D-provet** går genom `cargo clippy --locked` med den nya låsfilen här, på Linux. Windows visar sig på main.
