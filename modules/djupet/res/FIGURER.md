# Djupets figurer och målade bilder

Figurerna är tecknade i samma stil som Däckets (`modules/dacket/res/FIGURER.md`), och ägaren har sagt
ja till att de ligger i repot. Inget här är hämtat från ett spel eller ett varumärke.

| Fil | Vad |
| --- | --- |
| `svardsman.glb` | Däckets svärdsman med sju klipp: `Hugg` (1,53 s), `Vakt` (1,70), `Spring` (0,73), `Rulla` (1,87), `Traff` (1,67), `Faller` (3,00) och `Hugg2` (3,20). Bilden är Däckets, `modules/dacket/res/svardsman-0.png`, som manifestet pekar på |
| `krabba.glb` | krabban: 14 000 trianglar, 5,9 m bred, skelett om 23 leder (`Kropp`; `ArmP`, `ForeP`, `KloP` på +x-sidan och `ArmN` … på −x; `BenP1a`, `BenP1b` … `BenN4b`, benen framifrån). Inga klipp: `src/figures.rs` vrider lederna efter vad striden säger |
| `val.glb` | valen: 14 000 trianglar, 6,4 m lång, skelett om 7 leder (`Kropp`, `Rygg1`, `Rygg2`, `Stjart`, `Fena`, `FenaV`, `FenaH`), simmar av `src/figures.rs` |
| `valv.glb` | ett valv ur salen: 14 000 trianglar, 5,6 m högt, utan skelett; ritas nio gånger nära däcket med `MANY` |
| `valv-langt.vyt` | samma valv med 5 000 trianglar, tolv gånger längre bort: `vy-dev import modules/djupet/res/valv.glb modules/djupet/res --triangles 5000 --name valv-langt` |
| `*.vyt`, `krabba-0.png`, `val-0.png`, `valv-0.png` | vad `vy-dev import` gör av filerna; sidan bär `.vyt` i sin modul |

Så gjordes de:

1. En referensbild av varje sak, gjord med en AI-bildmodell med Däckets figurer som förebild för stilen.
2. Ett 3D-nät ur bilden med en AI-modell för bild till 3D (Meshy, genom Higgsfield). Svärdsmannens nya
   rörelser kommer ur samma bibliotek som hans hugg och är flyttade till hans eget skelett led för led,
   genom ledernas vilolägen.
3. Krabbans och valens skelett är räknade här i projektet: varje hörns avstånd längs ytan från klons och
   benens spetsar säger vilken led det följer, med mjuka övergångar vid lederna.
4. `cargo run -p vy-dev -- import modules/djupet/res/krabba.glb modules/djupet/res` och detsamma för de
   andra. Testet `djupets_figures_are_what_the_import_makes` i vy-dev prövar att `.vyt` och bilderna är
   just vad importen gör av filerna.

`hall.png` (1024 x 1024, 256 färger) är salen långt bort, målad med samma bildmodell; sidan lägger den
runt sig två gånger, den andra spegelvänd, så att ingen skarv syns. `ljus.png` och `tang.png` räknas av
`bilder.py`. Planken, träet, stenen, gnistorna och sakerna på däcket är Däckets, ur dess katalog.
