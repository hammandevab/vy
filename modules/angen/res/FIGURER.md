# Ängens figurer och målade bilder

Tecknade i samma stil som Däckets (`modules/dacket/res/FIGURER.md`), och ägaren har sagt ja till att de
ligger i repot. Inget här är hämtat från ett spel eller ett varumärke.

| Fil | Vad |
| --- | --- |
| `bjorn.glb` | en björn med mossa och löv: skelett om 24 leder och fyra klipp, `Rusar` (dess eget), `Vakt`, `Spring` och `Hugg` |
| `trad.glb` | ett lövträd, 6 000 trianglar |
| `*.vyt`, `*-0.png` | vad `vy-dev import` gör av filerna; sidan läser `.vyt` ur paketet (`vy_sdk::res`) |
| `himmel.png` | en dal med berg och skog under molnhimmel (1024 × 1024, 256 färger); sidan lägger den fyra gånger runt sig, varannan spegelvänd, så att ingen skarv syns |
| `mark.png` | gräsmarken uppifrån (512 × 512, 256 färger), som går att lägga sida vid sida |
| `stra.png` | nästan vit, lite ljusare i mitten av strået; dess `WIND` är gräsets |

Svärdsmannen är Djupets (`modules/djupet/res/svardsman.vyt`) och skuggan Hamnens
(`modules/hamnen/res/skugga.vyt`).

Så gjordes de:

1. En referensbild av björnen och av trädet, gjord med en AI-bildmodell med Däckets figurer som förebild
   för stilen, och `himmel.png` och `mark.png` med samma bildmodell. Ur himlen är bandet av grå moln
   närmast bergen taget bort, så att det blå syns från marken.
2. Ett 3D-nät ur bilden med en AI-modell för bild till 3D (Meshy, genom Higgsfield).
3. Björnens `Vakt` och `Spring` är svärdsmannens och `Hugg` skuggans, flyttade till björnens eget skelett
   led för led genom ledernas vilolägen.
4. Importen:

```sh
cargo run -p vy-dev -- import modules/angen/res/bjorn.glb modules/angen/res --triangles 7000
cargo run -p vy-dev -- import modules/angen/res/trad.glb modules/angen/res --triangles 2400
cargo run -p vy-dev -- import modules/angen/res/trad.glb modules/angen/res --triangles 900 --name trad-langt
```

Testet `angens_figures_are_what_the_import_makes` i vy-dev prövar att `.vyt` och bilderna är just det.
Taggarna, gräset, blommorna, stenarna och marken räknar sidan själv (`src/world.rs`).
