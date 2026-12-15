# Arena 25: fraktionernas egna vapen

Ägarens lista 14 december: fraktionerna ska ha helt olika gubbar, olika vapenset och olika
förmågor. Förmågorna kom i Arena 23 och gubbarna i Arena 24; det här är vapnen (del 2 i
`arena-23.md`).

## Vad som byggdes

- Varje fraktions butik säljer sex eller sju av spelets vapen, bland dem fraktionens eget, och
  ingen annan fraktions (`faction::arsenal`, `faction::sells`). Rummet vägrar ett köp utanför;
  ett vapen som ligger på marken tar vem som helst upp.
- Fyra nya vapen, nummer 12–15:
  - **Ljuddämpad pistol** (Infiltratörerna): pistolen de börjar med i stället för den vanliga.
    Lite svagare, hörs knappt och syns inte: inget spårljus, inget eko, inte hörd på långt håll,
    och magikerna ser inte den som skjuter med den.
  - **Stridsyxa** (Barbarerna): hugger som kniven men når 2,2 m, går genom västen och tar 70
    (105 för en barbar, vars blad tar en och en halv gång så mycket: ett hugg slår ut).
  - **Stav** (Magikerna): skjuter lysande skott (`nade::BOLT`) som flyger nästan rakt och smäller
    lite där de träffar: 55 på den de träffar, mindre inom en och en halv meter. Två träffar slår
    ut.
  - **Rälsgevär** (Cyborgerna): ett långsamt skott som går genom det mesta som inte är sten
    eller betong, nästan utan att tappa kraft.
- Kemisterna köper granater för halva priset (minorna för fullt) och bär två napalm.
- Bottarna köper det deras fraktion säljer: det de skulle ha köpt, eller det närmaste
  fraktionen har (`bot::instead`), och ett gevär där fraktionen inte säljer något
  prickskyttegevär. En skicklig cyborgbot köper rälsgeväret i prickskyttegevärets ställe; ingen
  bot köper yxan eller staven, och ingen tar upp dem. Kemisternas bottar köper napalm ibland.
- Sidan: butiken visar fraktionens vapen, priserna och vad de fyra gör; modeller och ljud för
  de fyra; skotten från staven och deras smällar; en kemists två napalm i hörnet.
- Trådens version 23.

| | Pistoler | Nära | Långt |
| --- | --- | --- | --- |
| Infiltratörerna | Ljuddämpad pistol, Revolver | K-pist, Hagelgevär | Karbin, Jaktgevär, Prickskyttegevär |
| Barbarerna | Pistol, Tung pistol | Hagelgevär, Lätt kulspruta, Granatkastare, Stridsyxa | Karbin |
| Magikerna | Pistol, Revolver | K-pist | Automatkarbin, Jaktgevär, Stav |
| Kemisterna | Pistol, Tung pistol | Hagelgevär, K-pist, Granatkastare | Karbin |
| Cyborgerna | Pistol, Tung pistol | K-pist, Lätt kulspruta | Karbin, Automatkarbin, Rälsgevär |

## Vad det kostade

- Fyrtio konformansfall ritades om: bottarna köper andra vapen och matcherna blir andra. `mvp`
  tas nu vid 91 s, där rundan tar slut. Fem nya fall: Barbarernas och Cyborgernas butik, och
  yxan, staven och rälsgeväret i handen.
- Ljudbanken växer med fyra skott, 72 kB; `arena.wasm` är 7,06 MB.
- De gamla testerna av vad alla har körs utan fraktioner (`State::without_factions`), och
  ögonblicken ger vapen direkt (`State::give`).

## Efter granskning 0102

- Yxan tar 70 (105 för en barbar): ett hugg slår ut den som har full hälsa. Stavens smäll räknas
  en halv meter närmare än där den small, så ett skott som träffar tar hela 55, och skotten lever
  1,2 s i stället för 2,5. Rummet har tjugo platser för det som flyger i stället för tolv.
- Magikerna ser inte märket över den som skjuter ljuddämpat, på sidan heller; bottarna minns om
  det senaste skottet var tyst, inte vad som är i handen.
- Bottarna tar inte upp staven eller yxan, svingar yxan om de har den och byter den mot ett
  gevär när de köper.
- Yxan hugger sönder trä som kniven, butiken säger vad den tar i en barbars hand, den
  ljuddämpade pistolen har ingen mynningsflamma, och staven och rälsgeväret laddas med egna ljud.
- De tre nya vapnen byggs efter de gamla, så att bilderna av dem är färdiga i fallens sista
  frame.
