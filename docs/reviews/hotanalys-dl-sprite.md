# Hotanalys: `dl_sprite` och `SPRITE` (ABI 1.1)

Skriven av byggagenten före någon kod, som CLAUDE.md kräver för en ny ABI-import, och rättad efter
granskning 0029 och 0030. Normativ text: `SPEC.md` bilaga D och SPEC-4.3.3–4. Importen är byggd,
och testerna som nämns här finns och är gröna.

## Vad

En import, `dl_sprite`, och en opkod, `SPRITE` (0x09, 28 byte). Den ritar en rektangel ur en av
paketets egna bilder över en rektangel på sidan, om man vill spegelvänd. Ingen toning, ingen
rotation, ingen filtrering: varje målpixel får färgen av exakt en källpixel, och vilken det blir
räknas i heltal (SPEC-D.3.2), så att processorn och grafikkortet inte kan välja olika.

Inget nytt kommer in i eller ut ur sandboxen. Bilden är en resurs i det signerade paketet, som
för `dl_image`. Ingen ny capability, ingen ny resurstyp, inget nytt minne. Det enda sidan får
tillbaka är en statuskod; en sida kan inte läsa pixlar.

Samtidigt får versionsreglerna två meningar (SPEC-4.3.3–4), eftersom det här är första gången
det finns mer än en minor-version.

## Vem kan missbruka

1. **En sida som vill läsa utanför bilden.** En källrektangel som sticker ut över bildens kant
   skulle få klienten att läsa minne som inte är bildens: en krasch eller, värre, andras pixlar
   på sidans yta.
2. **En övertagen flikprocess.** Listan går från flikprocessen till huvudprocessen
   (SPEC-9.1.2). Den som tagit över flikprocessen kan skriva vilka byte som helst i en `SPRITE`,
   förbi kontrollen i `dl_sprite`, och skicka en bild av annan storlek än den kontrollen såg.
   Huvudprocessen jämför inte bilden den får med manifestets mått.
3. **En sida som vill få klienten att arbeta för mycket.** Många eller mycket stora sprites,
   en källa om 8192 × 8192 till ett litet mål, eller mål med oändliga eller enorma koordinater.
4. **Olika bild i olika klienter.** Sidan själv kan inte se skillnaden, men författaren kan, och
   guldbilderna slutar betyda något. Risken är störst i fönstret: en skuggare som väljer
   källpixel med en division i flyttal får välja fel kolumn, eftersom grafikkort inte lovar att
   en division avrundas rätt (2,5 ULP räcker enligt `ARB_shader_precision`). Vid skala 1,5
   hamnar kvoten exakt på ett heltal i var tredje kolumn. Den risken finns för `IMAGE` i dag.
5. **En sida som ljuger om sin version.** En modul som säger 1.0 i manifestet men importerar
   `dl_sprite` ser ut att gå på varje klient men gör det inte.
6. **En äldre klient.** v0.3.2 och äldre kan inte `dl_sprite`.

## Hur begränsas det

1. `dl_sprite` kontrollerar källrektangeln mot den avkodade bildens storlek innan något läggs
   i listan, annars `E_ARG` och ingen post (SPEC-D.2.2). Villkoret är skrivet utan summor och
   räknas utan överflöde. Okända bitar i `flags` ger också `E_ARG`, så att de går att ge
   mening senare.
2. Huvudprocessen litar inte på listan. Varje ritväg (referensen, fönstrets mjukvaruväg och
   GL-vägen) kontrollerar själv rektangeln mot den bild den faktiskt har, och en `SPRITE` den
   inte kan rita ritar ingenting och hämtar ingen pixel (SPEC-D.3.4). Urvalet enligt
   SPEC-D.3.2 kan inte ge en kolumn eller rad utanför källrektangeln: kvoten är alltid minst 0
   och mindre än `sw`.
3. Kostnaden beror bara på hur mycket av målet som syns. Rasterbudgeten debiteras för målets
   yta på duken med samma vikt som `IMAGE` (SPEC-5.3.3), oberoende av källans storlek, och
   ritningen stannar där budgeten tar slut. Varje post räknas mot de 65 536 per bild
   (SPEC-6.1.6) och kostar bränsle per byte som alla andra. Koordinater som inte är ändliga,
   eller över 2^24, ritar ingenting, och ett stort mål klipps till duken innan något ritas. I
   fönstret används samma textur som `IMAGE` redan har laddat upp; antalet sprites ändrar inte
   minnet på grafikkortet. Ett ark som är större än kortets största textur ritas av
   processorn, som en sådan bild gör i dag.
4. Ritregeln är heltal från början till slut (SPEC-D.3.2): kanterna avrundas till sextondels
   pixlar och källpixeln är en heltalskvot. Processorn och skuggaren räknar samma tal, och
   två brickor intill varandra delar exakt samma kant, så det blir varken söm eller överlapp.
   Skuggaren prövar sin heltalsräkning mot processorns när fönstret öppnas, som den gör för
   polygoner, och lämnar annars över till mjukvaruvägen.
5. En modul får bara importera det som finns i den version manifestet anger (SPEC-4.3.4).
   Klienten avvisar annars modulen före laddning, och `vy-publish build` och `vy-dev build`
   vägrar bygga paketet och säger vad manifestet ska säga.
6. En klient avvisar ett paket som anger en nyare minor-version än dess egen, visar sidans
   `fallback` och säger vilken version sidan kräver (SPEC-4.3.3). De klienter som redan är
   släppta prövar bara major-versionen, men avvisar modulen ändå, i ABI-kontrollen, med felet
   "unknown import vy::dl_sprite". Har sidan en `fallback` visar de den utan att säga varför;
   det går inte att rätta i efterhand.

Kvar att känna till: i ett fönster om en megapixel eller mer kostar en bild i fullt fönster en
fjärdedel av rasterbudgeten (vikten 16 av 64 lager), och det gäller sprites också: tre hela
lager ryms, det fjärde gör det inte. I mindre fönster ryms fler (fyra i 1280 × 800).
Bränslet räcker till omkring 8 900 sprites per bild före sidans eget arbete. Det är gränser
för sidan, inte hot, och vikten står inte i specen; den prövas mot mätning.

## Test som bevisar begränsningen

| Hot | Test | Var |
| --- | --- | --- |
| 1 | `spec_d_2_2_dl_sprite_refuses_what_it_cannot_draw`: rektanglar på och över varje kant, negativa tal, noll, tal vars låga 16 bitar ser rätt ut, summor som slår runt, varje okänd bit i `flags`; rätt kod i rätt ordning och oförändrad lista | `vy-runtime`; samma villkor och ordning i SDK:ts värd för nativa tester, anropad förbi de typade anropen, `spec_d_2_1_sprite_binding` |
| 2 | `spec_d_3_4_a_sprite_the_list_lies_about_draws_nothing`: handskrivna listor med rektangel utanför bilden, tomma rektanglar, okända bitar, bild som saknas eller inte är avkodad; ingen pixel ändras och inget debiteras utöver postens plats | `vy-render` |
| 2 | samma listor i GL-testet: ingen instans läggs till, alltså ingen hämtad pixel; en sprite bortom skuggarens heltal lämnas till mjukvaruvägen | `vy-shell/tests/gl.rs` |
| 2 | fuzzmålet `display_list` ritar listan det avkodat mot en liten bild | `fuzz/` |
| 3 | `sprites_are_charged_for_what_shows`: sprites tills rasterbudgeten tar slut stannar där lika många `IMAGE` stannar; en källa om 1024 × 1024 kostar som en om 8 × 8; oändliga och enorma mål ritar ingenting eller klipps | `vy-render` |
| 4 | `spec_d_3_2_a_sprite_takes_the_pixels_the_rule_says`: slumpade källor (också långt in i stora ark), mål och skalor mot en modell som räknar regeln rakt av, varje pixel på duken | `vy-render` |
| 4 | `spec_d_3_2_sprite_placement_in_integers`: avrundningen av en negativ halva och ordningen i `(x + w)·s`, med tal räknade utanför koden; `spec_d_3_2_the_witnesses_draw_the_same_in_m3` håller den andra rastreraren till samma fall | `vy-render` |
| 4 | `spec_d_3_2_tiles_meet_without_seam_or_overlap`: brickor intill varandra täcker varje pixel exakt en gång | `vy-render` |
| 4 | `spec_d_3_3_a_mirrored_sprite_reads_its_source_backwards`: mot den speglade källan, för alla fyra kombinationer | `vy-render` |
| 4 | fönstrets mjukvaruväg och M3-rastreraren mot referensen byte för byte i de slumpade listorna, under klipp och med genomskinliga källor, där en redigering byter ruta eller spegling på stället, en av dem i taget | `vy-render` (`renderer.rs`, `raster.rs`) |
| 4 | klasserna `sprites =` och `sprite` i GL-testet: samma pixlar som referensen, inte bara inom SPEC-11.3.2; självprovet körs när rastreraren skapas och går förbi 2^31 i täljaren, där en division med tecken eller i flyttal ger andra pixlar | `vy-shell/tests/gl.rs` |
| 4 | guldbilder för referenssidan `sprites` | `conformance/` |
| 5 | `spec_4_3_4_a_module_imports_only_what_its_abi_has`: en modul som anger 1.0 och importerar `dl_sprite` avvisas; samma modul med 1.1 går | `vy-runtime` |
| 5 | `spec_4_3_4_the_client_holds_a_module_to_its_manifest`, `spec_4_3_4_build_refuses_a_module_newer_than_its_draft` och `spec_4_3_4_the_dev_build_holds_the_module_to_its_draft` | `vy-shell`, `vy-publish`, `vy-dev` |
| 6 | `spec_4_3_3_a_page_for_a_newer_client_shows_its_fallback_and_says_so`; `spec_4_3_3_a_newer_minor_is_refused` (paketet är fortfarande ett paket, så att `fallback` finns att visa) | `vy-shell`, `vy-manifest` |
| – | `spec_d_1_1_abi_1_1_only_adds` och `spec_5_3_5_abi_listing_is_frozen`, som låser `docs/ABI-1.0.md` till sin SHA-256 så att filen inte kan genereras om; `an_abi_that_is_not_frozen_is_not_released` binder statusraden i `SPEC.md` till spärrarna i arbetsflödena | `vy-abi`, `vy-cli` |

## Det som inte är prövat

- Ingen utanför projektet har läst det här.
- GL-vägen har aldrig körts på ett riktigt grafikkort, bara på llvmpipe. Heltalsräkningen i
  skuggaren är vald för att inte bero på kortets flyttal, och självprovet finns för de kort som
  ändå räknar fel, men inget av det har mött ett kort.
- Ett ark större än kortets största textur har inget eget test för `SPRITE`.
- Ingen släppt klient är körd mot en modul som importerar `dl_sprite`; beteendet där är läst ur
  koden vid v0.3.2.
