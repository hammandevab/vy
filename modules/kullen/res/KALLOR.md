# Var filerna kommer ifrån

- `hjalte`, `glodvakt`, `svard`, `glodslagga`, `block`, `klippa`, `mur` och `fyr`: former och bilder skrivna som kod av
  byggagenten åt ägaren, bakade till `.vyt` och WebP. `glodvakt-mellan` är väktaren i en enklare form för långt håll, med
  samma bild. Skeletten har en människas mått, och allt de gör, slag, steg, fall och tyget
  på dem, är räknat av kod (`verktyg/svard.py`, `verktyg/rorelse.py` och `verktyg/tyg.py` i vy2-repot). De får användas som
  resten av projektet (`LICENSE`), också i ett eget spel.
- `himmel-0` till `-5` och `himmel-topp`: himlen, räknad av kod ur luften, molnen och bergen. `src/light.rs` är ljuset ur samma räkning.
- `mark.bin` (och `rules/src/mark.bin`, höjderna som reglerna går på), `vaxter.bin` och `stenar.bin`: ön, och var allt växer och ligger.
- `trad.bin`, `orter.bin` och `sten.bin`: formerna på träden, det låga som växer, stenarna och murarna, tätt packade (`Opening` i `src/world.rs`).
- `ek`, `bjork`, `ronn`, `tall`, `gran`, `orter`, `gras`, `stig`, `sand`, `berg` och `strand`: bilderna till dem.
  Allt är skrivet som kod av byggagenten, i `smide/` i vy2-repot.
- `gnista.png`: ritad av kod.

`.vyt` är en modell som `vy_sdk::res` läser (`docs/SDK.md`, "Matte, platser, former och figurer").
