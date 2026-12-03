# Tassar: tio banor till, de som bor i banorna, och en boss

Gren `abi-1.1`, 3 december 2026. Skrivet av byggagenten. Ägaren bad om tio banor till, "lite mobs"
och en bana som är en boss med full mekanik.

## Vad som finns

- **Bana 6–15** i `modules/tassar/src/course/more.rs`: Parken, Stranden, Bondgården, Tivolit,
  Skogen, Gruvan, Vinterviken, Stationen, Fabriken och Verkstaden. Bana 1–5 är orörda: deras
  inspelade tangenter (`ways/1.txt`–`5.txt`) är oförändrade, och deras sex guldbilder skiljer
  bara i texten som säger hur många banor som finns ("av 15").
- **De som bor i banorna** (`course::Mob`, `world::Critter`): små som går eller sover, jagare
  som håller sig till sin gård, och höga som bara nås från kompisens huvud. En hatt i en hunds
  färg gör den till den hundens sak.
- **Rullband** (`course::Belt`): toppen på ett block bär det som står på den, och ett hopp från
  ett band som går tar bandets fart med sig.
- **Bossen** (`course::Boss`, `world::BossNow`): Storsugaren i Verkstaden. Den siktar i 1,5 s på
  den hund som står på dess golv, kör rakt fram, och är yr i sju sekunder om den kör in i en
  spärr som är uppe. Tre träffar på knappen på dess tak, 2,6 upp. Efter två träffar är båda
  spärrarna trasiga, och strömmen bryts i stället med två rosa knappar.
- **Två nya ljus** (skymning och gruva), åtta nya underlag, tält och parasoller.

## Mått som reglerna vilar på

| | |
| --- | --- |
| En hund hoppar | 1,72 högt, tar en kant på 2,00 och ett gap på 4,62 (mätt i spelet) |
| En liten är | 0,8 hög; en studs från den når 1,8 |
| En hög är | 2,3; den tas av den vars fötter är minst 1,95 upp när den kommer ner |
| Bossen är | 2,6; från kompisens huvud når ett hopp 3,17 |
| Kanten längs bossens väggar är | 0,3, så att den går att kliva upp på; därifrån når en ensam hund 2,02 |
| Spärrarna är | 2,2 höga uppe: ingen står på dem och tar sig vidare därifrån |

## Modulen byggs för storlek

Med femton banor blev modulen 276 189 byte med `opt-level = 3`. En träff i kompileringscachen
kostar i proportion till modulen (`docs/notes/cache-traff.md`), och CI-jobbet `bench` är redan
rött för Hopp 3D på 280 842 byte. Mätt på bana 1–15, samma kod:

| `opt-level` | Byte | En bildruta i spel | Dyraste bildruta som bygger |
| --- | --- | --- | --- |
| 3 | 276 189 | 0,28–0,52 M | 2,8–4,2 M |
| 2 | 251 857 | (bana 2: 0,36 M) | (bana 2: 2,9 M) |
| s | 188 400 | 0,33–0,59 M | 4,3–5,6 M |
| z | 160 460 | (bana 2: 0,48 M) | (bana 2: 6,1 M) |

Jag valde `s`: modulen är 189 122 byte (188 316 med fem banor), och dyraste bildrutan är 70 % av
budgetens 8 miljoner i stället för 53 %. Bilderna och spelet ändras inte av det: `vy-cli` spelar
upp alla femton banor mot den byggda modulen med tangenterna från den inbyggda körningen, och
kommer fram med samma tid och samma ben.

Samma grepp skulle troligen ta Hopp 3D under gränsen. Jag har inte prövat det: Hopp 3D bygger
sin värld efter bränsle, inte efter antal, så dess bilder vid ett visst bildrutenummer ändras.

## Vad testerna håller

Modulens egna tester är 26 (19 förut). De nya står i `docs/EXEMPEL.md` under Testerna. Alla
tester som gick igenom fem banor går nu igenom femton, också de två som håller att varje knapp
syns och att ingen plats att stå på är en gömd grop.

`vy-cli`: `spec_5_3_3_tassar_is_played_through_within_the_budget` spelar alla femton banor i
den byggda modulen, och `spec_5_3_3_tassar_keeps_the_budget_on_every_course` kör alla femton i
1280 × 800 och sex av dem i en liten och en bred ruta. Tillsammans tar de 52 s här.

| Bana | Bildrutor | Tid | Dyraste bildruta | Dyraste bild |
| --- | --- | --- | --- | --- |
| 6 Parken | 2 232 | 0:35 | 55 % | 34 % |
| 7 Stranden | 2 945 | 0:47 | 55 % | 28 % |
| 8 Bondgården | 3 005 | 0:48 | 55 % | 24 % |
| 9 Tivolit | 1 841 | 0:29 | 55 % | 40 % |
| 10 Skogen | 3 346 | 0:53 | 55 % | 21 % |
| 11 Gruvan | 2 945 | 0:47 | 70 % | 26 % |
| 12 Vinterviken | 2 441 | 0:39 | 57 % | 23 % |
| 13 Stationen | 1 445 | 0:23 | 55 % | 63 % |
| 14 Fabriken | 2 390 | 0:38 | 55 % | 29 % |
| 15 Verkstaden | 3 608 | 0:57 | 55 % | 26 % |

Tio nya konformansfall, ett per bana, i 800 × 600 strax efter start.

## Det som inte kräver två

Radiobilarna på tivolit, det första tåget på stationen och banden i sidled i fabriken är att
passa tiden eller hålla emot, var för sig. De små och jagarna utan hatt kan en hund ta ensam.

## Inte gjort

- **Ljud** och **sparade tider** finns fortfarande inte.
- **De som är tagna kommer inte tillbaka** förrän banan börjas om. En som faller efter att ha
  tagit en igelkott möter den alltså inte igen.
- **Bossen har ingen egen musik eller scen** när den är besegrad: den står still, lutar och
  släcker lamporna, och bron åker ut.
- **Stationens bild** är den dyraste för rasteriseringen, 63 % av budgeten. Jag har inte letat
  efter varför den är dyrare än de andra.
- **En tangent till för Lakrits hopp** (tangentbord utan höger Ctrl) finns inte.
