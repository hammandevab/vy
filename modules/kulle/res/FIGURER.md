# Kullens figurer

| Fil | Vad |
| --- | --- |
| `hjalte.glb` | svärdsmannen: nät med hud på 24 leder, svärdet som stel del på leden `svärd` under `RightHand`, sju klipp |
| `vakt.glb` | skuggan: nät med hud och fem klipp |
| `rorelser.vyt` | bara ett skelett och femton klipp: striden och stegen, tagna ur ett större spel av samma ägare |
| `hjalte.vyt`, `vakt.vyt` | vad `vy-dev import` gör av dem med `--moves rorelser.vyt` (vakten med `--triangles 2500 --clips Ga,Snurr`) |
| `hjalte.png`, `vakt.png` | deras målade bilder, som importen skriver ut ur filerna |
| `gnista.png` | gnistan i eld och slag |

Figurerna är tecknade med en AI-bildmodell och gjorda till 3D med en AI-modell för bild till 3D (Meshy, genom
Higgsfield), i december 2026. Rörelserna i `rorelser.vyt` har ägaren sagt ja till att lägga öppet här (31 december 2026): de
får användas som resten av projektet (`LICENSE`), också i ett eget spel. Inget är hämtat från ett spel eller ett varumärke. Testet
`kullens_figures_are_what_the_import_makes` i `vy-dev` prövar att `.vyt` och bilderna är just vad importen gör av filerna. Importen heter
`svardsman` och `skugga` där: filerna minns det namnet på sin bild.
