# Hopp med sprites

Skrivet av byggagenten. Ägaren ville se sprites i ett riktigt spel, men inte att Hopp byggdes om:
"gör en kopia av hopp fast med sprites! Vill ha kvar den gamla versionen". Sidan heter
`hoppsprite` och står beskriven för den som använder den i `docs/EXEMPEL.md`.

## Vad som är gjort

- `modules/hoppsprite` är en kopia av `modules/hopp` som den var den 1 december 2026 (commit
  50ae696), med ett eget crate-namn. `modules/hopp` är inte rörd.
- Roboten, fienderna, mynten och hjärtana ritas som `SPRITE` (`actors.rs`, `sprites.rs`).
  Öarna, havet, träden, flaggorna, fyren, raden och korten är Hopps.
- Bilderna förrenderas av `res/generate.py` ur Hopps egna lådor, färger och ljus, fyra gånger så
  stora och nedräknade med färgen vägd efter täckning, så att kanterna är mjuka utan mörk kant.
  Tre ark: `figur.png` 480 × 768, `fiender.png` 448 × 216, `ting.png` 432 × 48, sammanlagt 50 KB.
- Kameran i Hopp vrider sig aldrig, så hållet roboten ses ifrån är bara hållet den vänder sig åt.
  Alla åtta håll är ritade, inget speglat: ljuset kommer från vänster, och en spegling av höger
  sida hade varit belyst från höger. Valet görs utan trigonometri, som resten av sidan
  (`sprites::side`).
- Roboten är ritad sedd så brant som kameran ser den, 5,8 ned och 7,8 bakåt (omkring 37 grader),
  och inte från kamerans egen lutning (28 grader), som fienderna, mynten och hjärtat, som oftast
  står längre bort.
- Fienderna är skuggade per sida som Hopps `Pen::block` skuggar sina lådor, inte belysta som
  roboten. De syns bara framifrån, så speglingen åt vänster ändrar inte ljuset.
- Landar roboten blir den lika mycket lägre som i Hopp, där bara kroppen krymper; bilden trycks
  ihop till den höjden (`sprites::squashed`), så huvud och fötter blir också något lägre.
- Roboten är så stor som en enhet är 0,6 enheter över fötterna, inte vid fötterna: huvudet är
  närmare ögat än fötterna (granskning 0032:11).
- Saknas ett ark (modulen körd utan sitt utkast) ritas ingenting för den spriten, och resten av
  bilden ritas.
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

- Modulens 76 tester. Hopps tester gäller i kopian med fyra ändringar: att roboten syns prövas
  med dess sprite i stället för antennens linje; hjärtat likaså; testet av hur mycket en fiende
  ritas på varje nivå har ersatts av ett som prövar att en fiende är en sprite med rätt rad, rätt
  spegling, rätt storlek och plats och rätt steg; nivåernas förhållande får vara upp till 2,85
  från nivå 1 till 2 i stället för 2,8 (det är 2,806), eftersom nivå 1 skickar mindre när
  roboten är en sprite.
- Nya tester: robotens sprite för åtta håll, sex steg, ihoptryckt och blinkande; fiendernas;
  myntets steg som Hopp vrider det; valet av håll; och att talen i `sprites.rs` är skriptets och
  att PNG-filerna är så stora som utkastet säger. I `vy-cli` avkodas robotens ark och prövas så
  att varje rad vänder sig åt det håll sidan tror: ögonen bara i raderna som vänder sig mot ögat,
  ryggsäcken bakom.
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
  puls och ögon som blinkar finns inte, och ryggens lampa lyser men slår inte.
- En sprite är platt. Långt ut i ett brett fönster ser kameran figurerna lite från sidan, men
  bilden är ritad rakt framifrån kameran; Hopps lådor vred sig med perspektivet.
- Arken är ritade för ungefär skala 1. Vid skala 2 förstoras de omkring två och en halv gång och
  kanterna blir trappsteg; ark i dubbel storlek vore ett nästa steg.
- Ingen prestandamätning i ett fönster. Rasteriseringen av en sprite i mjukvaruvägen väger 16
  per pixel, som en bild; GL-vägen ritar dem i skuggaren.

## Granskning 0032 och vad den ändrade

En oberoende agent granskade kopian (`docs/reviews/0032-hopp-med-sprites.md`). Inget måste rättas
före sammanslagning; det som borde rättas är rättat:

1. **Roboten var belyst från fel håll snett åt vänster**, eftersom de hållen var speglingar. Alla
   åtta håll är nu ritade.
2. **Fienderna var omkring 12 % mörkare än i Hopp**: skriptet belyste dem som roboten. De skuggas
   nu som Hopps lådor.
3. **Fem fel skulle inga tester ha sett**: fiendens steg baklänges, en fiende en pixel för lågt,
   myntet som vrider sig åt fel håll, en fiende 0,9 % för stor, och ett ark ritat med roboten
   vänd åt andra hållet. Alla fem fälls nu av ett test.

Av noteringarna är också gjort: roboten blir lika mycket lägre som i Hopp när den landar; den ses
lika brant som kameran ser den och är så stor som en enhet är vid dess mitt; ett ark som saknas tar inte resten av bilden med sig;
skriptet för sajten tål tabbar i utkastet; skriptet säger vilka bibliotek det kördes med och har
inte kvar död kod; texterna som nämnde vilka sidor sajten hoppar över är rättade.

Granskaren läste rättningarna (uppföljningen på granskningssidan): fynd 1–3 rättade, de fem
mutanterna fälls. Två nya noteringar, båda gjorda efteråt: roboten var omkring 5 % mindre än
Hopps, eftersom skalan togs vid fötterna, och inget test band arkens nummer till utkastets
ordning, så ett ark med fel nummer hade bara gett en sprite som inte ritas. Det sista prövas nu i
`the_sheets_are_what_the_script_made`.


## Ägarens omdöme, 1 december 2026

Ägaren spelade kopian på sin dator och tycker att Hopp är mycket snyggare: figurerna i kopian
smälter ut, ser vridna ut mot världen och är inte lika skarpa. Han vill ha kvar Hopp som det är,
vad som än händer med sprites.

Det stämmer med hur bilderna görs. En sprite ritades en gång, i en storlek och från en vinkel, och
skalas sedan om varje bild efter avståndet och fönstrets skala; kanterna, som redan är mjuka i
arket, blir suddiga när bilden förminskas och trappiga när den förstoras. Ljuset och vinkeln är
inbakade, så roboten ses inte exakt som marken under den. Hopp ritar varje yta på nytt i den
storlek och från den vinkel kameran har just då.

Följder:

- `modules/hopp` ändras inte i utseende eller känsla utan ägarens ja (regeln står i `CLAUDE.md`).
  Sedan v0.3.2 skiljer sig Hopp bara i budgetsiffran på raden nederst, som blev lägre när
  avgiften per byte sänktes.
- Kopian ligger kvar som det enda riktiga provet av `SPRITE` i ett spel. Den ändrar inget i Hopp.
- Provet säger att sprites passar figurer som ritas i en fast storlek, som platt pixelgrafik i
  hela multipler, och inte figurer som växer och krymper med avståndet. Det är underlag för
  ägarens beslut om att låsa ABI 1.1, inte ett beslut.
