# Hopp med sprites

Skrivet av byggagenten. Ägaren ville se sprites i ett riktigt spel, men inte att Hopp byggdes om:
"gör en kopia av hopp fast med sprites! Vill ha kvar den gamla versionen". Sidan heter
`hoppsprite` och står beskriven för den som använder den i `docs/EXEMPEL.md`.

## Vad som är gjort

- `modules/hoppsprite` är en kopia av `modules/hopp` som den var den 1 december 2026 (commit
  50ae696), med ett eget crate-namn. `modules/hopp` är inte rörd.
- Roboten, fienderna, mynten och hjärtana ritas som `SPRITE` (`actors.rs`, `sprites.rs`).
  Öarna, havet, träden, flaggorna, fyren, raden och korten är Hopps.
- Bilderna förrenderas av `res/generate.py` ur Hopps egna lådor, färger och ljus, från kamerans
  lutning (sinus 8/17), fyra gånger så stora och nedräknade med färgen vägd efter täckning, så
  att kanterna är mjuka utan mörk kant. Tre ark: `figur.png` 480 × 480, `fiender.png` 448 × 216,
  `ting.png` 432 × 48, sammanlagt 32 KB.
- Kameran i Hopp vrider sig aldrig, så hållet roboten ses ifrån är bara hållet den vänder sig åt.
  Fem håll räcker; de tre åt vänster är speglingar. Valet görs utan trigonometri, som resten av
  sidan (`sprites::side`).
- Sidans egen räkning av vad en bild kostar har fått en post för sprites (28 byte och 400 i eget
  arbete) och ett nytt värde för en ytas arbete, 840 i stället för 905. Hopps 905 var anpassat
  till ytor där robotens och myntens räknades in, och de var dyrare att räkna ut än öarnas. Med
  905 räknade kopian sina bilder för dyra, mest på nivå 5 (0,8 hundradelar av budgeten) och minst
  på nivå 1 (0,2), i takt med antalet ytor.
- Topplistan sparas under nyckeln `hoppsprite`, så att de två sidorna inte delar lista.
- Startkortet heter "Hopp med sprites"; raden överst säger "Hopp" som förut.
- Manifestet anger ABI 1.1 och de tre arken som resurser. `tools/publish_site.sh` hoppar över
  varje utkast vars ABI inte är 1.0, så sidan kommer på den publika sajten med den release som
  bär 1.1. Provbygget för Windows har den med en egen `.cmd`.

## Prövat

- Modulens 74 tester. Hopps tester gäller i kopian med fyra ändringar: att roboten syns prövas
  med dess sprite i stället för antennens linje; hjärtat likaså; testet av hur mycket en fiende
  ritas på varje nivå har ersatts av ett som prövar att en fiende är en sprite med rätt rad, rätt
  spegling och rätt storlek; nivåernas förhållande får vara upp till 3 från nivå 1 till 2 i
  stället för 2,8, eftersom nivå 1 skickar mindre när roboten är en sprite.
- Nya tester: robotens sprite för åtta håll, sex steg, ihoptryckt och blinkande; fiendernas;
  valet av håll och myntets steg; och att talen i `sprites.rs` är skriptets och att PNG-filerna
  är så stora som utkastet säger.
- 16 konformansfall, Hopps fall med samma händelser. Testet som håller botens spel till fallen
  gäller också kopian.
- `vy-cli`: `spec_5_3_3_hoppsprite_keeps_the_budget_through_a_run`, Hopps långa körning för
  kopian: 22 körningar om omkring 800 bilder, ingen över budgeten, den dyraste 3,10 M (39 %),
  rasteriseringen som mest 11 % av sin budget. Sidans räkning som mest 1,6 hundradelar under och
  4,2 över; Hopps i samma körningar 2,5 under och 4,6 över. Budgettesternas sidor får nu
  utkastets resurser.

## Det som inte är prövat

- **Hur det ser ut och känns i ett fönster.** Guldbilderna är referensens rasterisering; ägaren
  har inte spelat sidan än.
- Sprites har ingen dimma, och figurerna ritas likadant på varje nivå och på varje avstånd, där
  Hopp ritade dem enklare långt bort och på låga nivåer. Glöden kring mynt och hjärtan, antennens
  puls, ryggens lampa och ögon som blinkar finns inte.
- En sprite är platt. Långt ut i ett brett fönster ser kameran figurerna lite från sidan, men
  bilden är ritad rakt framifrån kameran; Hopps lådor vred sig med perspektivet.
- Ingen prestandamätning i ett fönster. Rasteriseringen av en sprite i mjukvaruvägen väger 16
  per pixel, som en bild; GL-vägen ritar dem i skuggaren.
