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
| Barbarerna | 125 i hälsa, kniven tar 1,5 gånger | Stridsrop: lagkamrater inom 10 m springer fortare och tar mindre skada i fem sekunder | Stridsyxa: längre hugg, tyngre |
| Magikerna | Hälsan kommer tillbaka långsamt efter fem sekunder utan skada | Eldklot: ett klot som flyger rakt och tänder en liten eld där det slår ner | Stav: skjuter långsamma, lysande skott |
| Kemisterna | Elden skadar dem inte, och röken bländar dem inte | Giftmoln: ett grönt moln som skadar motståndare i det | Granater till halva priset, två napalm |
| Cyborgerna | Rustning och hjälm gratis varje runda, inget fallskador | Skanning: motståndare inom 30 m syns genom väggar i tre sekunder för hela laget | Rälsgevär: går igenom väggar |

## Ordning

1. Ramen: fraktion per lag, tråden, förmågans drag och laddning, sidans text. Egenskaperna.
2. Förmågorna, en i taget, med ljud och bild.
3. Vapnen, med modeller.
4. Bottarna, konformansfall, granskning och PR. Kanske två PR: först 1–2, sedan 3–4.
