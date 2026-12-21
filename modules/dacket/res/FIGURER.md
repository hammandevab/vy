# Däckets figurer och målade bilder

Figurerna och ytornas bilder är tecknade, efter ägarens önskan om en "mysigt tecknad 3D-värld".
Ägaren har sagt ja till att de ligger i repot. Inget här är hämtat från ett spel eller ett
varumärke.

## Figurerna

| Fil | Vad |
| --- | --- |
| `svardsman.glb` | svärdsmannen: nät med hud på 24 leder, svärdet som stel del på leden `svärd` under `RightHand`, klippet `Hugg` (1,53 s) |
| `magiker.glb` | magikern: nät med hud på 24 leder, klippet `Kast` (2,7 s) |
| `svardsman.vyt`, `magiker.vyt` | vad `vy-dev import` gör av dem; sidan bär dem i sin modul |
| `svardsman-0.png`, `magiker-0.png` | figurernas målade bilder, 1024 x 1024, som importen skriver ut ur filerna |

Så gjordes de:

1. En referensbild av varje figur i tecknad stil, gjord med en AI-bildmodell.
2. Ett 3D-nät med skelett och ett klipp ur bilden, gjort med en AI-modell för bild till 3D
   (Meshy, genom Higgsfield).
3. Bilden i filen sparad som PNG i 1024 x 1024, svärdet lagt som en nod under handen, klippet
   omdöpt till `Hugg` respektive `Kast`, och det filen inte använder taget bort
   (tangentvektorerna och den ursprungliga bilden).
4. `cargo run -p vy-dev -- import modules/dacket/res/svardsman.glb modules/dacket/res` och
   detsamma för `magiker.glb`. Testet `dackets_figures_are_what_the_import_makes` i vy-dev prövar
   att `.vyt` och bilderna är just vad importen gör av filerna.

Nätet är stort för en importerad figur: omkring 15 000 trianglar var, i 5 respektive 3 delar om
högst 8 192 hörn. Sidan laddar upp en del per frame, så att ingen frame går över budgeten.

## Ytornas bilder

`plankor.png` (däcket, 1024 x 1024), `tra.png` (skrovet, relingen, riggen och lasten), `segel.png`,
`sten.png` (husen, tegel) och `kaj.png` (kajens kullersten), de fyra sista 512 x 512. Målade med en
AI-bildmodell i samma stil som figurerna, nedskalade och sparade i 256 färger. De har ingen höjd i
alfa: sidan lägger ingen `RELIEF`, ritstilens linjer och toner gör det arbetet.

`gnista.png` och `band.png` räknas av `bilder.py`.
