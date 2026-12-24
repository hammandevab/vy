# Hotanalys: gnistor och band i 3D-lagret (ABI 1.9)

Byggagenten skrev den före koden, som CLAUDE.md kräver för en ny ABI-import. Den täcker två
importer, `dl_sparks` och `dl_trail`, och två opkoder, `SPARKS` (0x16, 19 + 24 · gnistor byte) och
`TRAIL` (0x17, 18 + 20 · punkter byte). Normativ text finns i `SPEC.md` bilaga L.4 och L.5.
Bakgrunden är `docs/3d-lager/studio/README.md`, steg 2: eld, gnistor och spåret efter ett svärd,
som i dag görs med `GLASS` av egna modeller och då kostar en `GLASS` per gnista.

Lagret de lägger till är 3D-lagret i bilaga D, med glaset i H, skuggan i vrår i I och huden i L.2.
Deras hotanalyser (`hotanalys-3d-lager.md`, `hotanalys-ljus-och-glas.md`, `hotanalys-motor-2.md`,
`hotanalys-hud-och-leder.md`) gäller fortfarande för allt som inte står här.

## Vad

- **`dl_sparks(ptr, count)`** lägger en `SPARKS` i listan: en bild, en färgton, ett rutnät i bilden
  (1–16 rutor per sida), flaggan `adderande` och 1–16 384 gnistor om 24 byte, var och en ett läge,
  en storlek, en färg med alfa, en ruta i bilden och en vridning. Klienten gör av varje gnista en
  kvadrat vänd mot ögat och ritar dem som glas.
- **`dl_trail(ptr, count)`** lägger en `TRAIL` i listan: en bild, en färgton, flaggan `adderande`
  och 2–256 punkter om 20 byte, var och en ett läge, en bredd och en färg med alfa. Klienten gör av
  punkterna ett band vänt mot ögat och ritar det som glas.
- Var gnistorna är, hur de rör sig och när de slocknar räknas i sidan, med sina egna slumptal om den
  vill. Klienten har ingen slump, ingen klocka och inget tillstånd mellan bilderna för dem: det som
  ritas är en funktion av listan.

Ingen ny capability, inget nät, ingen lagring, inga nya resurser, ingen ny händelse och ingen
modell att ladda upp. Det enda sidan får tillbaka är statuskoder.

## Vem kan missbruka

1. **En sida som vill få klienten att läsa fel minne.** Ett `count` som får `ptr + 24 · count` att
   gå förbi modulens minne eller att räknas fel; en `cell` utanför bildens rutnät.
2. **En övertagen flikprocess.** Den kan lägga vilka `SPARKS` och `TRAIL` som helst i listan, förbi
   kontrollerna i importerna (SPEC-9.1.2), med fel `count`, för många gnistor eller tal utanför sina
   intervall.
3. **En sida som vill få klienten att arbeta för mycket.**
   - många gnistor: klienten gör fyra hörn och två trianglar av varje, på processorn, varje bild;
   - stora gnistor: en kvadrat som täcker hela fönstret kostar ett helt fönster att blanda, och
     tusen sådana tusen fönster;
   - långa band med breda bitar, och band vars punkter ligger bakom ögat;
   - bytena: en lista med 65 536 gnistor är 1,5 MB som går från fliken till huvudprocessen och till
     grafikkortet varje bild.
4. **En sida som vill krascha grafikkortets drivrutin.** NaN, oändligheter och enorma tal i lägen,
   storlekar och bredder; ett band vars punkter ligger på samma ställe, så att riktningen inte går
   att normera.
5. **Olika bild i olika klienter, och olika bild två gånger.** Kvadraterna och banden räknas med
   `cos`, `sin` och normering; en klient som hade slump eller tid i dem skulle rita olika.
6. **En sida som vill se något den inte ska.** Läsa tillbaka hörnen, eller mäta tiden.
7. **En sida som ljuger om sin version.** En modul som säger 1.8 och importerar `dl_sparks`.

## Hur begränsas det

1. **Allt prövas innan det används** (SPEC-L.4.1, SPEC-L.4.2). `count` prövas mot 1–16 384 och
   2–256 innan opkodens storlek räknas, och opkodens storlek mot listans plats och SPEC-D.4.3 innan
   byten läses (SPEC-9.3.8). Varje läge, storlek och bredd ska vara ändligt med belopp högst 2^20,
   storlekar och bredder inte negativa, `cells` 1–16, varje `cell` mindre än `cells · cells` och
   varje gnistas sjätte byte 0.
2. **Den som ritar litar inte på listan** (SPEC-L.4.5). Renderaren prövar varje `SPARKS` och `TRAIL`
   igen när den gör lagret: antalet gnistor och punkter, ordningen i listan, högst 65 536 gnistor
   och samma intervall som importerna. En `SPARKS` eller `TRAIL` som
   inte håller ritar ingenting; en lista som bryter mot ordningen eller gränserna får inget lager.
3. **Arbetet är begränsat och betalt.**
   - Varje `SPARKS` och `TRAIL` räknas som en `MESH` i SPEC-D.4.3, med två trianglar och fyra hörn
     per gnista och två trianglar och två hörn per punkt i ett band (SPEC-L.4.3). Tillsammans med
     listans `MESH`, `BEND` och `GLASS` är det högst 4 096 opkoder, en miljon trianglar och en miljon
     hörn: klienten räknar aldrig fram mer än en miljon hörn för gnistor och band i en bild. På
     grafikkortets väg skickas tre hörn per triangel, så den största listan blir omkring tre
     miljoner hörn, 107 MB, i en bild (granskning 0152, fynd 5). Den listan är 10 MB och ryms inte
     i en sidas frame-budget: den kräver en övertagen flikprocess.
   - Klienten gör hörnen först när listan har prövats mot gränserna, så en lista över dem kostar
     inget sådant arbete, som för `BEND` (`spec_l_3_1_a_list_past_the_vertices_bends_nothing`).
   - Rasteriseringens budget räknar rutan kring varje triangel som klienten gör, som för en `GLASS`,
     och en enhet per hörn (SPEC-9.3.3). En gnista som täcker fönstret betalar för fönstret, och
     det som inte ryms ritas inte.
   - `dl_sparks` och `dl_trail` debiteras per byte av sin opkod och per triangel (SPEC-9.3.4), så en
     sida som lägger många gnistor betalar för dem ur sin egen budget.
   - Listan har sin storlek som förut (SPEC-6.1.6, SPEC-9.3.2): 65 536 gnistor ryms bara om listan
     har plats för dem.
4. **Inga tal som en drivrutin inte tål.** Lägen, storlekar och bredder är ändliga och högst 2^20,
   och `R0` och `R1` kommer ur en `SCENE` som har prövats (SPEC-D.6.1): ett hörn är då ändligt i
   `f32`. En riktning med längden 0 blir 0 (SPEC-L.5.2), så ett band vars punkter sammanfaller får
   bredden 0 och ritar ingenting. Grafikkortet får hörnen klara, som en vanlig buffert; inga index
   går förbi den.
5. **Samma bild, och samma bild igen.** Klienten har ingen slump och ingen klocka i reglerna
   (SPEC-L.5.1, SPEC-L.5.2): samma lista ger samma hörn. Hörnen görs av samma kod på processorn för
   referensen och för grafikkortet, och bilden hålls till referensen med SPEC-11.3.3:s gräns i
   `vy-shell`s GL-test. Determinismen för listan själv (SPEC §2, princip 5) är sidans: Däcket tar
   sina gnistor ur ett frö och tiden i bilder, och dess test ger samma lista två gånger.
6. **Inget går tillbaka till sidan** utom statuskoden. Hur lång tid hörnen tar ser sidan bara som
   sin egen budget.
7. **Versionen.** En modul som importerar `dl_sparks` eller `dl_trail` men säger en lägre ABI än 1.9
   vägras före laddning (SPEC-4.3.4).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1. Numren, signaturerna, opkoderna och att inget ändras | `spec_l_1_1_abi_1_9_only_adds`, `spec_l_4_1_sparks_and_trail_signatures` (vy-abi) |
| 1. Ordningen och felkoderna i `dl_sparks` och `dl_trail` | `spec_l_4_1_dl_sparks_tries_in_the_order_given`, `spec_l_4_2_dl_trail_tries_in_the_order_given` (vy-runtime) |
| 1, 3. Ordningen i 3D-delen och gränserna | `spec_l_4_3_sparks_and_trail_stand_among_the_glass` (vy-dl) |
| 2. Opkoderna på tråden och avkodningen | `spec_l_4_4_sparks_and_trail_on_the_wire` (vy-dl) |
| 2. Renderaren prövar varje `SPARKS` och `TRAIL` | `spec_l_4_5_the_drawer_does_not_trust_sparks_or_a_trail` (vy-render) |
| 3. En lista över gränserna gör inga hörn | `spec_l_4_5_a_list_past_the_limits_makes_no_vertices` (vy-render) |
| 3. Budgeten räknar rutorna och hörnen | `spec_l_4_6_sparks_and_a_trail_are_charged_as_glass` (vy-render) |
| 3. Debiteringen | `spec_9_3_4_what_sparks_and_trail_are_charged` (vy-runtime) |
| 4, 5. Reglerna, och grafikkortet inom gränsen | `spec_l_5_1_a_spark_is_a_square_facing_the_eye`, `spec_l_5_2_a_trail_is_a_band_facing_the_eye`, `spec_l_5_3_sparks_and_a_trail_are_drawn_as_glass` (vy-render), `gl_draws_sparks_and_a_trail_as_the_reference_does` (vy-shell, Xvfb) |
| 5. Däckets gnistor ur ett frö, samma lista varje gång | `the_fire_flies_on_time_and_every_run_is_the_same`, `the_fire_and_the_sword_are_sparks_and_trails` (modules/dacket) |
| 7. Versionen | `spec_l_1_1_a_1_8_module_may_not_import_dl_sparks` (vy-runtime) |

## Vad som inte är prövat

- Grafikkortets väg på ett riktigt grafikkort, och med WebGL 2 i Chrome: som för `BEND` ritar inget
  av webbvisningens prov en sida med ABI 1.9.
- Hur lång tid det tar att göra hörnen på referensdatorn. Här, i ett release-bygge på en kärna av en
  Xeon på 2,1 GHz, tar listans högsta 65 536 gnistor (262 144 hörn) 2,7 ms och 999 936 hörn av band
  5,9 ms (`docs/3d-lager/studio/README.md`, "Byggt").
- Mjuka gnistor, som tonar ut där de möter en yta (planens `mjuk`), är inte med: de kräver att
  glaset läser djupet bakom sig, som WebGL 2 inte ger i samma pass. Planen säger varför.
