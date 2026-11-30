# Hotanalys: `dl_sprite` och `SPRITE` (ABI 1.1)

Skriven av byggagenten före någon kod, som CLAUDE.md kräver för en ny ABI-import. Normativ text:
`SPEC.md` bilaga D och SPEC-4.3.3–4. Testerna som nämns här finns som ignorerade skal i samma
commit som spec-ändringen och blir gröna när importen byggs.

## Vad

En import, `dl_sprite` (nummer 33), och en opkod, `SPRITE` (0x09, 28 byte). Den ritar en
rektangel ur en av paketets egna bilder över en rektangel på sidan, om man vill spegelvänd.
Ingen toning, ingen rotation, ingen filtrering: varje målpixel får färgen av en källpixel.

Inget nytt kommer in i eller ut ur sandboxen. Bilden är en resurs i det signerade paketet, som
för `dl_image`. Ingen ny capability, ingen ny resurstyp, inget nytt minne. Det enda sidan får
tillbaka är en statuskod.

Samtidigt får versionsreglerna två meningar (SPEC-4.3.3–4), eftersom det här är första gången
det finns mer än en minor-version.

## Vem kan missbruka

1. **En sida som vill läsa utanför bilden.** En källrektangel som sticker ut över bildens kant
   skulle få klienten att läsa minne som inte är bildens: en krasch eller, värre, andras pixlar
   på sidans yta.
2. **En övertagen flikprocess.** Listan går från flikprocessen till huvudprocessen
   (SPEC-9.1.2). Den som tagit över flikprocessen kan skriva vilka byte som helst i en `SPRITE`,
   förbi kontrollen i `dl_sprite`, och skicka en bild av annan storlek än den kontrollen såg.
3. **En sida som vill få klienten att arbeta för mycket.** Många eller mycket stora sprites,
   en källa om 8192 × 8192 till ett litet mål, eller mål med oändliga eller enorma koordinater.
4. **En sida som vill rita olika på olika datorer.** Om klienter väljer olika källpixel vid
   en kant går sidor att känna igen maskiner på, och guldbilderna slutar betyda något.
5. **En sida som ljuger om sin version.** En modul som säger 1.0 i manifestet men importerar
   `dl_sprite` ser ut att gå på varje klient men gör det inte.
6. **En äldre klient.** v0.3.2 och äldre kan inte `dl_sprite`.

## Hur begränsas det

1. `dl_sprite` kontrollerar källrektangeln mot den avkodade bildens storlek innan något läggs
   i listan: `sx ≥ 0`, `sy ≥ 0`, `sw ≥ 1`, `sh ≥ 1`, `sx + sw` och `sy + sh` inom bilden,
   annars `E_ARG` och ingen post (SPEC-D.2.2). Summorna räknas utan överflöde. Okända bitar i
   `flags` ger också `E_ARG`, så att de går att ge mening senare.
2. Huvudprocessen litar inte på listan. Varje ritväg (referensen, fönstrets mjukvaruväg och
   GL-vägen) kontrollerar själv rektangeln mot den bild den faktiskt har, och en `SPRITE` den
   inte kan rita ritar ingenting och läser ingenting (SPEC-D.3.4). Dessutom kläms varje
   källkoordinat till källrektangeln i själva uppslaget, så att inte ens ett avrundningsfel
   kan nå en pixel utanför (SPEC-D.3.2).
3. Kostnaden beror bara på hur mycket av målet som syns. Rasterbudgeten debiteras för målets
   synliga yta med samma vikt som `IMAGE` (SPEC-5.3.3), oberoende av källans storlek, och
   ritningen stannar där budgeten tar slut. Varje post räknas mot de 65 536 per bild
   (SPEC-6.1.6) och kostar bränsle per byte som alla andra. Koordinater som inte är ändliga tal
   ritar ingenting, och ett enormt mål klipps till duken innan något ritas. I fönstret
   används samma textur som `IMAGE` redan har laddat upp; antalet sprites ändrar inte
   minnet på grafikkortet.
4. Ritregeln är en likhet som en maskin kan pröva: en `SPRITE` ritar samma pixlar som `IMAGE`
   med `fit` 2 ritar av en bild som bara består av källrektangeln (SPEC-D.3.2), och en speglad
   ritar samma pixlar som en ospeglad ritar av den speglade källan (SPEC-D.3.3). Referensen
   och fönstrets mjukvaruväg räknar med heltal och IEEE 754 och ger samma byte överallt;
   GL-vägen hämtar källpixeln med heltalskoordinater och hålls till SPEC-11.3.2.
5. En modul får bara importera det som finns i den version manifestet anger (SPEC-4.3.4).
   Klienten avvisar annars modulen före laddning, och `vy-publish` och `vy-dev` säger det
   redan vid bygget.
6. En klient avvisar ett paket som anger en nyare minor-version än dess egen och säger vilken
   version sidan kräver (SPEC-4.3.3); sidans `fallback` visas (SPEC-8.3.1). De klienter som
   redan är släppta prövar bara major-versionen, men de avvisar modulen ändå, i ABI-kontrollen,
   med felet "unknown import vy::dl_sprite". Ingen äldre klient kör alltså en sida den inte kan
   rita; den säger det bara sämre.

Kvar att känna till: en bild i fullt fönster kostar en fjärdedel av rasterbudgeten (vikten 16
av 64 lager), och det gäller sprites också. En bakgrund av brickor som täcker hela fönstret
plus två lager till ryms, ett tredje gör det inte. Det är en gräns för sidan, inte ett hot, och
vikten står inte i specen; den prövas mot mätning när `SPRITE` är byggd.

## Test som bevisar begränsningen

| Hot | Test | Var |
| --- | --- | --- |
| 1 | `spec_d_2_2_dl_sprite_refuses_what_it_cannot_draw`: rektanglar på och över varje kant, negativa tal, noll, tal över 65 535, summor som slår runt, varje okänd bit i `flags`; `E_ARG` och oförändrad lista | `vy-runtime` |
| 2 | `spec_d_3_4_a_sprite_the_list_lies_about_draws_nothing`: handskrivna listor med rektangel utanför bilden, okända bitar och bild som saknas; ingen pixel ändras, ingen krasch, i referensen och i mjukvaruvägen, och samma listor i GL-testet | `vy-render`, `vy-shell` |
| 2 | avkodaren i `vy-dl` läser 0x09 och fuzzmålet för listor täcker den | `vy-dl` |
| 3 | `sprites_are_charged_for_what_shows`: sprites tills rasterbudgeten tar slut stannar där lika många `IMAGE` stannar; en källa om 8192 × 8192 kostar som en om 8 × 8; oändliga och enorma mål ritar ingenting eller klipps | `vy-render` |
| 4 | `spec_d_3_2_a_sprite_is_the_image_of_its_source`: slumpade källor, mål, skalor och klipp, byte för byte mot `IMAGE` med `fit` 2 av den beskurna bilden, i referensen och i mjukvaruvägen | `vy-render` |
| 4 | `spec_d_3_3_a_mirrored_sprite_is_the_mirrored_source`: samma sak mot den speglade källan, för alla fyra kombinationer | `vy-render` |
| 4 | klassen `sprite` i GL-testet mot referensen inom SPEC-11.3.2; guldbilder för referenssidan | `vy-shell`, `conformance/` |
| 5 | `spec_4_3_4_a_module_imports_only_what_its_abi_has`: en modul som anger 1.0 och importerar `dl_sprite` avvisas; samma modul med 1.1 går | `vy-runtime` |
| 6 | `spec_4_3_3_a_newer_minor_is_refused`: ett manifest med högre minor än klientens avvisas med versionen i felet | `vy-manifest` |
| – | `spec_d_1_1_abi_1_1_only_adds`: varje import, opkod och kod i 1.0 finns kvar oförändrad, och `docs/ABI-1.0.md` är byte för byte den frysta | `vy-abi`, `vy-cli` |

## Det som inte är prövat

Ingen utanför projektet har läst det här. GL-vägen har aldrig körts på ett riktigt grafikkort
(bara på llvmpipe), och det gäller den här opkoden också när den är byggd.
