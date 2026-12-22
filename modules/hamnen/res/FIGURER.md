# Hamnens figurer och målade bilder

Tecknade i samma stil som Däckets (`modules/dacket/res/FIGURER.md`), och ägaren har sagt ja till att de
ligger i repot. Inget här är hämtat från ett spel eller ett varumärke.

| Fil | Vad |
| --- | --- |
| `skugga.glb` | en skuggvarelse med horn: skelett och fem klipp, `Hugg`, `Spring`, `Vakt`, `Traff` och `Faller` |
| `stand.glb` | ett marknadsstånd med randigt tak |
| `luftskepp.glb` | ett luftskepp med segel |
| `*.vyt`, `*-0.png` | vad `vy-dev import` gör av filerna; sidan bär `.vyt` i sin modul |

Svärdsmannen är Djupets (`modules/djupet/res/svardsman.vyt`), och husen, båtarna, fyren, tunnorna,
lådorna, lyktorna, himlen och molnen är Däckets.

Så gjordes de:

1. En referensbild av varje sak, gjord med en AI-bildmodell med Däckets figurer som förebild för stilen.
2. Ett 3D-nät ur bilden med en AI-modell för bild till 3D (Meshy, genom Higgsfield).
3. Skuggans rörelser är svärdsmannens, flyttade till dess eget skelett led för led genom ledernas
   vilolägen. Klippen är alltså samma som i Djupet och kostade ingenting nytt.
4. Importen gör dem så grova som en full kaj kräver:

```sh
cargo run -p vy-dev -- import modules/hamnen/res/skugga.glb modules/hamnen/res --triangles 2500
cargo run -p vy-dev -- import modules/hamnen/res/stand.glb modules/hamnen/res --triangles 5000
cargo run -p vy-dev -- import modules/hamnen/res/luftskepp.glb modules/hamnen/res --triangles 8000
```

Testet `hamnens_figures_are_what_the_import_makes` i vy-dev prövar att `.vyt` och bilderna är just det.
