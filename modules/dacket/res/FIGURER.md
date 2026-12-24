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
| `kapten.glb` | kaptenen vid rodret: 24 leder, klippet `Ropa` (7,53 s) |
| `matros.glb` | matrosen vid masten: 24 leder, klippet `Dra` (4,73 s) |
| `pirat.glb` | piraten som anfaller: 24 leder, svärdet som hos svärdsmannen, klippet `Anfall` (4,37 s) |
| `kapten.vyt`, `matros.vyt`, `pirat.vyt` och deras `-0.png` | som för de två första |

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

Svärdsmannen och magikern har omkring 15 000 trianglar var, de tre andra 12 000, i delar om högst
8 192 hörn. Sidan läser en figur per frame och laddar upp en del per frame, så att ingen frame går
över budgeten. De tre senare gjordes på samma sätt, med rörelserna ur samma bibliotek; kaptenens,
matrosens och piratens referensbilder gjordes med svärdsmannens och magikerns som förebild för
stilen.

## Sakerna

`tunna`, `lada`, `lykta`, `rep` (en rephög), `roder`, `kanon`, `bat` (en fiskebåt) och `fyr`, var
och en som `.glb`, `.vyt` och `-0.png`. En referensbild i samma stil för var och en, och ett 3D-nät
med en AI-modell för bild till 3D (Hunyuan3D eller Meshy, genom Higgsfield) med några tusen
trianglar. I filen: bilden sparad som PNG i 512 x 512 i 256 färger, det filen inte använder taget
bort, och en ny rotnod som ställer saken på y = 0, mitt på x och z, och skalar den till sin höjd i
meter: tunnan 1,0, lådan 0,72, lyktan 0,38, rephögen 0,18, rodret 1,3, kanonen 0,75, båten 3,2 och
fyren 26. Var de står räknar `src/ting.rs`; de står stilla, så sidan räknar deras meshar en gång.

## Himlen och husen

`himmel.png` (1024 x 1024, ett målat panorama över solnedgången som går ett varv runt kupolen) och
`fasad-korsvirke.png` och `fasad-tra.png` (512 x 512, husfasader som läggs en gång från marken till
takfoten och så många gånger i bredd som behövs), målade med samma bildmodell.

## Ytornas bilder

`plankor.png` (däcket, 1024 x 1024), `tra.png` (skrovet, relingen och riggen), `segel.png`,
`sten.png` (kajens mur) och `kaj.png` (kajens kullersten), de fyra sista 512 x 512. Målade med en
AI-bildmodell i samma stil som figurerna, nedskalade och sparade i 256 färger. De har ingen höjd i
alfa: sidan lägger ingen `RELIEF`, ritstilens linjer och toner gör det arbetet.

`gnista.png`, `band.png` och `vant.png`, vantens nät för `CUT` (SPEC bilaga L.20), räknas av
`bilder.py`.
`lykta-sken.png`, lyktans karta för `MATTER` (SPEC bilaga L.18), räknas av `sken.py` ur
`lykta-0.png`: blå där bilden är ljus och varm, glaset, och svart annars; 256 × 256.
