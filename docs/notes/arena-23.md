# Arena 23: fraktionerna

Ägarens punkt 6 (14 december): fem fraktioner, Infiltratörerna, Barbarerna, Magikerna, Kemisterna
och Cyborgerna, med egna egenskaper, vapen och förmågor. I utslagning och zonspel får varje lag en
fraktion på måfå för matchen. I Sist kvar är alla lika.

## Ramen

- Vid matchens start drar rummet en fraktion till varje lag ur sitt frö, olika för de två lagen
  (`State::faction: [u8; 2]`). I Sist kvar är båda `NO_FACTION`.
- Varje fraktion har en egenskap som alltid gäller, en förmåga på en tangent och ett eget vapen i
  butiken.
- Förmågan: tangenten X (en ny handling, `act::ABILITY`), ett nytt drag `Input::Ability { seq, t }`.
  En laddning när rundan börjar, sedan en ny efter en viss tid. Sidan visar fraktionens namn och
  förmågans laddning i hörnet, och i början av rundan "Ni är Barbarerna".
- Tråden: svaret får lagens fraktioner och spelarens laddning. Trådens version 20.
- Bottarna använder förmågan med enkla regler.

## Fraktionerna

| | Egenskap | Förmåga | Vapen |
| --- | --- | --- | --- |
| Infiltratörerna | Stegen hörs på halva avståndet | Skugga: nästan osynlig i fyra sekunder, bryts av ett skott | Ljuddämpad pistol: inget spårljus, tyst |
| Barbarerna | 110 i hälsa (först 125), kniven tar 1,5 gånger | Stridsrop: laget inom 10 m tar en tredjedel mindre skada i fem sekunder | Stridsyxa: längre hugg, tyngre |
| Magikerna | Ser den i det andra laget som skjuter genom väggar i två sekunder | Eldklot: ett klot som flyger i en båge och tänder en liten eld där det slår ner | Stav: skjuter långsamma, lysande skott |
| Kemisterna | Elden skadar dem inte, och röken bländar dem inte | Giftmoln: ett grönt moln som skadar motståndare i det | Granater till halva priset, två napalm |
| Cyborgerna | Rustning och hjälm gratis varje runda | Skanning: motståndare inom 30 m syns genom väggar i tre sekunder för hela laget | Rälsgevär: går igenom väggar |

## Ordning

Ägaren förtydligade samma kväll: fraktionerna ska ha helt olika gubbar, vapen och förmågor, och
inte spelas lika alls. Saker släpps till Windows en i taget, och Mac väntar i CI tills spelet är
som han vill på Windows.

1. Del 1 (den här grenen): fraktion per lag, tråden, förmågorna med ljud och bild, egenskaperna,
   bottarna och sex konformansfall.
2. Del 1b: egna gubbar för varje fraktion, två varianter var, gjorda i `res/make_figures.py`.
   Sist kvar behåller dagens sex.
3. Del 2: varje fraktions egen vapenuppsättning i butiken, med modeller (Arena 25,
   `arena-25.md`).

## Vad som blev i del 1

- Stridsropet gör laget en tredjedel tåligare i fem sekunder, men inte snabbare. En högre fart
  skulle kräva att alla berörda figurers banor börjar om när ropet tar slut, och det ger lite.
- Magikernas egenskap blev att de ser den i det andra laget som skjuter, genom väggar, i två
  sekunder. Hälsa som kommer tillbaka av sig själv vore en ny sorts händelse för varje magiker i
  en motor utan tick, och fick stå tillbaka.
- Cyborgernas skydd mot fallskada föll bort: det finns ingen fallskada i spelet.
- De lättaste bottarna använder inte sina förmågor. Det gör att de gamla proven om lätta bottar
  och granater håller.
- Fraktionerna dras ur rummets frö och matchens nummer, inte ur rummets slump. Därför delar
  rummet ut allt annat som förut.
- Sidan ritar en infiltratör i sin skugga som skimrande luft. Den syns lite tydligare för det egna
  laget. Ett stridsrop lyser rött på figurerna och i kanten av spelarens bild, och en skanning
  ger röda märken med avstånd genom väggarna. Giftmolnet är grönt. En kemist ser inte röken, men
  ser giftet.
- Infiltratörernas steg hörs med 30 procent av ljudet.
