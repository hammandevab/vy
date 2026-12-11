# PR #26 – Arena 12 och 13: inspelade ljud, Bruket och fler hus på Byn

Granskad: `origin/main..fcbb474` (grenens huvud), sex commits och provbyggets instruktioner. Jag
skrev inte koden och har inte ändrat i den. Mina tester ligger i `modules/arena/src/review_0074.rs`
och `modules/arena/rules/src/review_0074.rs` (en rad var i `lib.rs` tar in dem): fem stycken, två
gröna och tre röda som är ignorerade.

**Dom.** Slå ihop efter fynd 1 och 2. Inget av dem stoppar sidan eller rummet, och båda rättas
med en rad eller två:

- **Bör före merge:** bottarna på Bruket fastnar vid två av vapenställena (fynd 1).
- **Bör före merge:** under varje tak på varje bana låter stegen som brädor, också på asfalt,
  betong och sand (fynd 2). Det hör ägaren direkt.
- **Liten:** ett skott uppifrån som träffar spelaren viner förbi (fynd 3). **Liten, text:** fyra
  påståenden i dokumenten stämmer inte (fynd 4).

Resten håller: rutnätet ger exakt samma ytor, ljuden håller sig inom ABI 1.3:s gränser och
framens budget, listan med 64 vapen klarar att vara full, rummet hinner ikapp med god marginal och
Arena går i den släppta klienten 0.6.1.

**Vad ändrades.** Sidans 35 framräknade ljud är ersatta av 64 inspelade (QOA, 125 tagningar) som
sidan avkodar själv, med steg och nedslag efter underlaget och händernas arbete efter vapnet. Byn
får kyrka, skjul, stånd och fler hus, och Sist kvar får en bana till, Bruket.

**Spec-id som berörs.** Inga ändras. Jag har mätt mot SPEC-F.2.2, SPEC-F.2.4 och SPEC-F.2.6
(ljudens gränser), SPEC-5.3.3 och SPEC-12.2.4 (framens budget) och SPEC-4.1.4 (modulens storlek).

**Risk.** Fynd 1 syns i varje match på Bruket där en bot går efter de vapnen. Fynd 2 hörs på de
banor där de flesta matcherna spelas. Fynd 3 och 4 är små.

**Bevis.**

- Arena: sidan har 188 gröna och 2 ignorerade tester, reglerna 187 gröna och 1 ignorerat, också
  med `-p arena-rules --release`. De ignorerade är mina, och jag har sett dem falla av rätt skäl.
  fmt, wasm32-clippy och `clippy --tests` är rena.
- Alla 44 konformansfall för Arena går igenom. Dyrast är `fonsterhopp` (68 %), `bruket` och
  `hallen` tar 50 %, och den högsta rastreringen är 76 % (`rokfyra`). `tools/arena_cases.py` skriver
  `cases.toml` och manifestet byte för byte som de är incheckade.
- `check-abi`: ABI 1.3 OK, och inget importeras ur 1.4. Manifestet säger `"abi": "1.3"`.
  Modulen är 2,38 MB (gränsen är 8 MB).
- Rummet: jag lät 40 rum av varje slag hinna ikapp tio sekunder i taget genom tio minuter. På Byn
  blev det 27,9–36,8 miljoner bränsle (main: 24,5–35,6), på Bruket 22,4–38,9 och i lagens spel
  27,0–39,0 (main: 27,0–38,8). Högst var författarens rum med frö 9000 på Byn, 41,7 miljoner. Det
  är under 42 % av en begärans 100 miljoner.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad: inga nya importer.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Ger rutnätet samma ytor? | Ja. Rutnätet hittar en kloss om den delar en ruta med en annan, och sidan prövar sedan bara dem, i listans ordning och med samma villkor som förut. Då blir modellen densamma om varje kloss som rör en annan finns bland dem. Författarens test visar det på alla banor. Mitt test visar det på 400 påhittade banor med negativa tal, hörn på rutornas gränser och en enhet från dem, klossar som bara rör varandra med en sida, kant eller ett hörn, platta klossar och klossar över många rutor. |
| Ljudens gränser (bilaga F) | 125 tagningar och musikens 15 delar blir 140 ljud av 256, omkring 9 MB av 16 MiB (författarens test). Ingen tagning är längre än 3 s, alltså 144 KB av 4 MiB, i 24 000 Hz. Sidan spelar högst 31 ljud i en frame, så gränsen på 64 nås aldrig. |
| Framens budget | Avkodningen görs bara i lugna frames och aldrig i samma frame som en modell byggs. Fallen med rum kör igenom den, och den dyraste framen blev 68 %. |
| 64 vapen på marken | Ett svar med 64 vapen ryms (granskning 0055:s test, med 500 byte kvar). Den som tar upp ett vapen i utbyte mot sitt eget tar först bort det från listan, så ett byte trycker inte ut något. När listan är full går det äldsta, som noteringen säger. Byn börjar med 62 av 64. |
| Rummets bränsle | Se Bevis. Ingen risk att en begäran tar slut på bränsle. Däremot stämmer två av siffrorna i texten inte (fynd 4). |
| Banorna | Författarens tester gäller också Bruket: vägarna, platserna att vakna på, att vapnen går att nå och att bottarna spelar matcher till slut. Jag lät en bot hämta varje vapen från fyra håll, och då hittade jag fynd 1. Stånden, skjulet och kyrkans bänkar lämnar plats för en figur, och marken svarar rätt om de nya golven och väggarna (mitt gröna test). |
| Trådformatet 11 | Sidan och rummet byggs ur samma källa. `vy-room`:s tester jämför byte för byte, också på Bruket. |
| Klienten 0.6.1 | Se Bevis: Arena importerar inget ur ABI 1.4. |

## Fynd

**1 (bör före merge). Bottarna på Bruket fastnar vid två vapenställen.** En bot går först till
den plats på banans vägar som ligger närmast vapnet och därifrån rakt mot det. Två av Brukets
vapen når den aldrig. Boten blir stående och står kvar en minut senare.

- Ett vapen ligger i kyrkan vid väggen med dörren (15,0; 11,2 m). Platsen närmast det ligger
  *utanför* väggen (15,0; 9,0), alltså samma fel som Byns stugor hade innan de fick en plats
  inne. På Byn har kyrkan en plats inne som ligger närmare.
- Ett annat ligger mitt på hallens hög med lårar (3 × 4 m, 0,75 m upp). Det går inte att nå från
  golvet, och ingen bot hoppar. Författarens test räknar med en figur som står uppe på lårarna.
- Rättning: lägg till en plats i kyrkan vid det vapnet, som stugorna fick. Lägg hallens vapen vid
  kanten av högen, eller gör högen mindre.
- Rött test: `review_0074_a_bot_reaches_every_weapon_it_goes_for_on_bruket`.

**2 (bör före merge, en rad). Under ett tak låter stegen som brädor på alla banor.**
`sound::ground_of` ger brädor för banans golv under ett tak eller en våning ovanför, och det
gäller före banans tema. Det var tänkt för Byns hus, men det gäller på alla banor.

- På Hamnen, Lagret och Borgen var vartenda av spelarens steg under ett tak brädor, fast golvet
  där är asfalt, betong eller sand. Landningen efter ett hopp och ett skott i det golvet går
  samma väg i koden (`Client::ground_at`).
- Rättning: låt taket räknas bara på Byn och Bruket (tema 6 och 7).
- Ägarens beslut i samma fråga: på Byn ser man gräs men hör brädor i husen, i det öppna skjulet
  och i ladan. Kyrkan och hallen har fått egna golv. Om det man ser och hör ska stämma, kan husen
  få golv av brädor som kyrkan.
- Rött test: `review_0074_a_step_under_a_roof_on_the_teams_maps_sounds_of_their_floor`.

**3 (liten). Ett skott uppifrån som träffar spelaren viner förbi.** Noteringen och EXEMPEL.md
säger att en kula som träffar spelaren inte viner. Sidan prövar ändå varje skott och avgör bara
efter var linjen passerar närmast örat. Från samma höjd slutar träffen framför örat och hörs
inte. Från 5 m upp och 5 m bort gav träffar i magen och bröstet, där rummet själv hittar dem, ett
vinande. Författarens test låter träffen sluta i själva örat. Rättning: anropa inte `whiz` när
`h.b` är spelaren. Rött test: `review_0074_a_bullet_that_hits_the_player_is_not_heard_going_past`.

**4 (liten, text).** Inget test.

- EXEMPEL.md: "tio sekunders spel med nio bottar räknas på omkring 19 miljoner". Det är 27–39
  miljoner, både på main och på grenen. Testet som "håller det under en tredjedel" går igenom för
  sitt rum (32,1 av 33,3), men 12 av mina 40 rum ligger över.
- Bruket "22–29 miljoner": ett av 40 rum tog 38,9.
- Huvudet i `conformance/cases.toml` (skrivet av `tools/arena_cases.py`) säger fortfarande "sina
  ljud, ett per frame (35 frames)".
- `bruket.rs` säger att torget är grus, men det är gräs, både i bilden och i stegen.

**Smått.**

- `Client::later` håller högst 64 planerade ljud, och de som har avbrutits behåller sin plats
  tills deras tid är inne. Om nästan alla laddar om samtidigt kan spelarens egen omladdning
  tystna. Jag har inte sett det hända.
- Vapnet i Byns nordvästra hörn (−64; 64 m) når en bot inte österifrån. Det gör den inte på main
  heller. Vapnen i tornen (6 och 9 m upp) går bottarna aldrig efter, som förut.

## Vad jag inte kunde pröva

Hur det låter; spel i ett riktigt fönster mot en riktig server; vad avkodningen ensam kostar
(jag har mätt hela frames i fallen); provbygget för Windows.

## Mina tester

| Test | |
| --- | --- |
| `review_0074_the_grid_finds_every_solid_that_touches_another_anywhere` (sidan) | grön |
| `review_0074_the_ground_tells_the_new_buildings_floors_and_walls` | grön |
| `review_0074_a_bot_reaches_every_weapon_it_goes_for_on_bruket` | röd, ignorerad, fynd 1 |
| `review_0074_a_step_under_a_roof_on_the_teams_maps_sounds_of_their_floor` (sidan) | röd, ignorerad, fynd 2 |
| `review_0074_a_bullet_that_hits_the_player_is_not_heard_going_past` (sidan) | röd, ignorerad, fynd 3 |

**Rekommendation.** Merge efter fynd 1 och 2. Fynd 3 är en rad och fynd 4 några ord, och båda kan
tas samtidigt.
