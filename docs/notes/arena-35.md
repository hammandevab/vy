# Arena 35: marginal i tornfallet på Staden

Anteckningen till Arena 34 (under "Utanför den här grenen"): fallet `stadentornettrangsel` kostade
99 % av en bilds budget i bild 132, 7 951 451 bränsle av 8 000 000 (SPEC-5.3.3, SPEC-12.2.4).
Bränslet är deterministiskt, så fallet föll inte, men nästa ändring av Staden eller sidans
ritning kunde ta det över budgeten och stoppa varje PR.

## Vad som kostade

Mätt med en `vy-cli` byggd lokalt med en logg över bränslet vid varje anrop till värden och
tillfälliga märken i sidan (ingetdera är incheckat). Bild 132 före:

- **2,21 miljoner: en del av Stadens kjolar** (`Skirts(2, 5)`). Bilden före ritade 257 709
  trianglar, strax under `HEAVY` (260 000), så `Three::hold` höll inte tillbaka den.
- **1,58 miljoner: att ta upp det spelaren står vid** (`Client::pick_by_itself`, `drop_near`,
  `my_body`). `walk_among` frågar efter de andra i vägen tre gånger (300, 200 och 100 ms före
  bilden), och varje gång gick `pick_blocks` de fyra närmaste figurernas banor från banans början:
  0,52 miljoner per fråga. Två av dem står mot andra och tar sina steg en ms i taget.
- **0,85 miljoner: var de andra står** (`Client::place`): varje figurs bana gången från början,
  tre av dem 0,23–0,26 miljoner var.
- 2,79 miljoner: scenens meshar (0,73 i sidan och 2,06 klientens 8 per triangel).
- 0,35 miljoner: HUD:en.

Banorna gicks om hela vägen i varje bild och kostade mer ju längre sedan rummets senaste svar:
fallet har ett svar (bild 63), och varje bild efter det gick alla banor från början igen. Samma
sak gällde `ielden` och `napalm` (90 %), fem fall på 71–73 % (`minor`, `bygger`, `barrikad`,
`sprangdeg`, `sprangdeglagd`, nu 58–60 %) och `granatkastare` (83 %, nu 75 %).

## Vad som ändrades

- **`Client::course_body` går vidare från där den var.** För varje figur behåller sidan var
  banan gicks till vid de sex senaste ögonblicken den frågades om (`Walked`), med banan, kartan
  och det av den som är borta som nyckel: det är allt gången beror av. En bild går vidare från
  det senaste behållna ögonblicket vid eller före det den frågar om. Gången en ms i taget
  (`Ground::walk`) blir densamma var den än delas, och det håller ett test.
- Reglerna, rummets modul och det sidan ritar är oförändrade. Ingen guldbild är omritad.

## Prövat

- Sidan: tre nya tester i `src/tests35.rs`:
  - `a_course_walked_on_is_the_course_walked_whole`: i alla 112 fall med ett rum är varje figur
    där dess bana gången hela vägen har den, vid de ögonblick bilderna frågar efter i två
    sekunder utan svar;
  - `a_frame_walks_each_course_on_from_the_frame_before`: i `stadentornettrangsel` går den första
    bilden 31 334 ms banor, och varje bild efter den högst 17 ms per figur och ögonblick;
  - `the_walk_is_the_same_however_it_is_cut`: rum fulla av bottar på alla kartor i en halv minut,
    varje bana delad någonstans.
- Konformans: alla 120 Arenas fall går igenom med en `vy-cli` byggd från main, i en tillfällig rot
  med bara Arenas fall, före och efter. Samma fyra små avvikelser som på main (`nekad` 0,017 %,
  `staden` 0,042 %, `stadentornet` 0,020 %, `stadencyklar` 0,042 %); alla andra 0,000 %.
- Storlek: `arena.wasm` är 7 353 753 byte (main 7 351 977, taket 7 400 000). Regelmodulen är
  oförändrad, 1 241 739 byte.
- fmt, clippy för wasm32 och nativt med `-D warnings`, reglernas och sidans tester.

## Mått: dyraste bilden i Arenas fall

| Fall | Före | Efter |
| --- | --- | --- |
| `stadentornettrangsel` | 99,4 % (bild 132) | 78,7 % (bild 132) |
| `ielden` | 90,5 % (bild 132) | 74,3 % (bild 131) |
| `napalm` | 90,4 % (bild 132) | 74,2 % (bild 131) |
| `stadentornet` | 76,6 % (bild 136) | 69,1 % (bild 136) |
| `lavinenslador` | 85,2 % (bild 92) | 85,3 % (bild 92) |
| `lavinenbacken` | 85,1 % (bild 92) | 85,2 % (bild 92) |
| `lavinenkronet` | 84,8 % (bild 92) | 84,9 % (bild 92) |
| `lavinen` | 84,5 % (bild 92) | 84,7 % (bild 92) |
| `lavinentunneln` | 84,1 % (bild 92) | 84,3 % (bild 92) |

- De fem dyraste före: `stadentornettrangsel`, `ielden`, `napalm`, `lavinenslador` och
  `lavinenbacken`. Efter: Lavinens fem första i tabellen.
- I `stadentornettrangsel` kostar bild 132 nu 6 299 231: kjoldelen 2,21 miljoner, allt före
  scenen 0,88 (förut 2,53) och scenen och HUD:en som förut. Sista bilden kostar 68 % (förut 89 %).
- 71 fall blev billigare, 9 kostar lika mycket och 40 kostar upp till 15 000 bränsle mer
  (0,19 % av budgeten, mest `fjalletskidakare`, 82,6 till 82,8 %): det sidan behåller kostar
  något i en bild där banorna ändå var korta.

## Det som återstår

- **Lavinen är nu dyrast**, 84,0–85,3 % i sina sju fall, alla i bild 92: den första delen av
  Lavinens kjolar, 2,6 miljoner, byggs i ett lopp, där inget hålls tillbaka. Virvelns kjolar
  kostar på samma sätt (83 %). Att bygga kjolarna billigare eller hålla tillbaka dem i ett lopp
  skulle ge marginal där; det senare ändrar i vilken bild de kommer, och kanske fallens bilder.
- `stadentornettrangsel` bygger fortfarande Stadens kjolar i bilder som ritar strax under
  `HEAVY`; med det kostar den 79 %.
