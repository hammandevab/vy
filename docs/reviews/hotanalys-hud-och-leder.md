# Hotanalys: hud och leder i 3D-lagret (ABI 1.9)

Byggagenten skrev den före koden, som CLAUDE.md kräver för en ny ABI-import. Den täcker två
importer, `m3_skin` och `dl_bend`, och en opkod, `BEND` (0x15, 74 + 48 · leder byte). Normativ
text finns i `SPEC.md` bilaga L. Bakgrunden är `docs/3d-lager/studio/README.md`: ägaren vill att
grafiken matchar en studios, och figurer som böjer sig är det första steget dit.

Lagret de lägger till är 3D-lagret i bilaga D, med ljuset och glaset i H och skuggan i vrår och
reliefen i I. Deras hotanalyser (`hotanalys-3d-lager.md`, `hotanalys-ljus-och-glas.md`,
`hotanalys-motor-2.md`) gäller fortfarande för allt som inte står här.

## Vad

- **`m3_skin(ptr, len)`** laddar upp en modell som `m3_model` gör, men varje hörn har därtill fyra
  leder (en byte var) och fyra vikter (en byte var, summan 255), och modellen har ett antal leder,
  1–256. Den får ett id ur samma följd som andra modeller, räknas i instansens kvot (4 096 modeller,
  64 MiB) och släpps med `m3_drop`.
- **`dl_bend(model, ptr, joints)`** lägger en `BEND` i listan: det en `MESH` har (matris, bild,
  färgton, glans, flaggor) och `joints` matriser om 3 × 4. Klienten ritar modellen som den `MESH`
  den vore, med varje hörn flyttat av en blandning av sina leders matriser.
- Skelettet, animationen och blandningen mellan rörelser räknas i sidan. Klienten böjer bara.

Ingen ny capability, inget nät, ingen lagring, inga nya resurser, ingen ny händelse. Det enda sidan
får tillbaka är statuskoder och modellens id.

## Vem kan missbruka

1. **En sida som vill få klienten att läsa fel minne.** Ett `len` eller ett `joints` som pekar
   utanför modulens minne, ett `len` som inte stämmer med huvudet, ett index eller en led utanför
   modellen.
2. **En övertagen flikprocess.** Den kan skicka vilka modeller med hud som helst till
   huvudprocessen, och vilka `BEND` som helst i listan, förbi kontrollerna i importerna
   (SPEC-9.1.2).
3. **En sida som vill få klienten att arbeta för mycket.**
   - böjningen, ett arbete per hörn och bild som klienten gör på processorn för att räkna
     budgeten och i referensen för att rita;
   - en liten modell vars leder sträcker den över hela fönstret, så att rasteriseringen blir
     större än viloläget säger;
   - ledmatriserna, som går till grafikkortet varje bild;
   - minnet: modeller med hud är 44 byte per hörn i stället för 36.
4. **En sida som vill krascha grafikkortets drivrutin.** NaN, oändligheter och enorma tal i
   ledmatriserna; en blandning vars matris saknar invers; en led som pekar förbi matriserna.
5. **Olika bild i olika klienter.** Grafikkortet böjer i sitt hörnprogram och referensen på
   processorn, i olika ordning.
6. **En sida som vill se något den inte ska.** Läsa tillbaka de böjda hörnen, eller mäta tiden.
7. **En sida som ljuger om sin version.** En modul som säger 1.8 och importerar `dl_bend`.

## Hur begränsas det

1. **Allt prövas innan det används** (SPEC-L.2.1, SPEC-L.2.2). `len` prövas mot det största en
   modell med hud kan vara innan något kopieras, och `joints` mot 1–256 innan opkodens storlek
   räknas; det som kan nekas av längder och id:n ensamma nekas innan byten läses (SPEC-9.3.8).
   Varje hörn prövas som i SPEC-D.5.1, varje led mot modellens antal och varje hörns vikter mot
   summan 255. Varje tal i matrisen och i ledmatriserna ska vara ändligt med belopp högst 2^20.
2. **Den som ritar litar inte på listan** (SPEC-L.2.5). Huvudprocessen prövar varje modell från
   fliken med samma funktion som `m3_skin` (`vy_render::Model::read`, genom `vy_ipc::accept_model`)
   och samma kvot. Renderaren prövar varje `BEND` igen: modellen ska finnas och ha hud, antalet
   leder vara modellens, värdena i sina intervall, högst 1 024 `BEND` och 65 536 leder i listan.
   En `BEND` som inte håller ritar ingenting. Ett hörns led är alltid under modellens antal, som är
   `BEND`:s, så ingen läsning går förbi matriserna, varken i referensen eller i grafikkortets
   textur.
3. **Arbetet är begränsat och betalt.**
   - Varje `BEND` räknas som en `MESH` i SPEC-D.4.3: högst 1 000 000 hörn och trianglar i listan
     för `MESH`, `BEND` och `GLASS` tillsammans. Böjningen är alltså högst en miljon hörn per bild:
     klienten böjer först när listan har prövats mot gränsen, och en lista över den böjs inte alls.
     Varje hörn kostar en enhet av rasteriseringens budget (SPEC-9.3.3).
   - Rutorna som budgeten räknar är de böjda trianglarnas, inte viloläget: en modell som sträcks
     över fönstret betalar för fönstret. Därför böjer klienten lägena på processorn också när
     grafikkortet ritar.
   - Ledmatriserna är högst 65 536 i en lista, 3 MiB. De ligger tätt efter varandra i en textur om
     högst 768 × 256 punkter, så 1 024 `BEND` med en led var tar en rad och inte 1 024 (granskning
     0150, fynd 4).
   - `dl_bend` debiteras per byte av sin opkod och per triangel, som `dl_mesh`; `m3_skin` per
     byte, som `m3_model` (SPEC-9.3.4).
   - Modeller med hud räknas i instansens 64 MiB med hela sitt `len`.
4. **Inga tal som en drivrutin inte tål.** Ledmatriserna är ändliga och högst 2^20; ett hörns
   böjda läge är då högst omkring 2^42, och efter `MESH`-matrisen och ögat fortfarande ändligt i
   `f32`. Den böjda normalen kan bli omkring 2^62 och efter `MESH`-matrisens kofaktorer omkring
   2^105, vars kvadrat flödar över (granskning 0150, fynd 5). Därför normeras den i hörnet, efter
   böjningen och före `MESH`-matrisen (SPEC-L.3.1): delad med sitt största belopp och sedan med sin
   längd, så att inget tal i räkningen blir större än 1, och 0 när den är 0. Efter `MESH`-matrisen
   är den då högst omkring 2^41. En blandning utan invers ger normalen 0, som förblir 0.
   Grafikkortet läser matriserna med `texelFetch` ur en textur av `RGBA32F` utan filtrering, med
   index som alltid ligger i texturen.
5. **Samma bild inom gränsen.** Reglerna är skrivna i reella tal (SPEC-L.3.1), referensen ritar
   guldbilderna, och grafikkortets väg hålls till den med SPEC-11.3.3:s gräns i `vy-shell`s
   GL-test.
6. **Inget går tillbaka till sidan** utom statuskoden och modellens id, som för `m3_model`. Hur
   lång tid böjningen tar ser sidan bara som sin egen budget, som för en `MESH`.
7. **Versionen.** En modul som importerar `m3_skin` eller `dl_bend` men säger en lägre ABI än 1.9
   vägras före laddning (SPEC-4.3.4).

Verktyget `vy-dev import`, som gör tillgångarna, kör på utvecklarens dator och inte i klienten. Det
avkodar en fils adress innan det prövar den, och läser bara filer i glTF-filens mapp eller under
den: varje del av sökvägen ett vanligt namn (inga `..`, ingen rot eller enhet), inga `\`, `:` eller
NUL, och filen, länkar följda, i mappen (granskning 0150, fynd 1). Det prövar varje accessors och
bilds slut mot sin buffert med kontrollerad aritmetik innan det reserverar något, en accessor får
hålla högst 2^24 tal och tillgången med sina bilder högst 64 MiB (fynd 2). Klippens nycklar räknas
mot de 64 MiB innan varje kanal läses, så att en liten fil med många kanaler på samma accessor inte
får verktyget att hålla mer än en tillgång kan vara (granskning 0150, efter rättningarna).

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1. Numren, signaturerna, opkoden och att inget ändras | `spec_l_1_1_abi_1_9_only_adds`, `spec_l_2_1_skin_and_bend_signatures` (vy-abi) |
| 1. Formatet och varje vägran i `m3_skin` | `spec_l_2_1_m3_skin_refuses_what_is_not_a_skinned_model` (vy-render), `spec_l_2_1_m3_skin_tries_in_the_order_given` (vy-runtime) |
| 1. Ordningen och felkoderna i `dl_bend` | `spec_l_2_2_dl_bend_tries_in_the_order_given` (vy-runtime) |
| 1, 3. Ordningen i 3D-delen och gränserna 1 024 och 65 536 | `spec_l_2_3_bend_stands_after_relief_and_before_glass`, `spec_l_2_3_a_list_holds_1024_bend_and_65536_joints` (vy-dl) |
| 2. Huvudprocessen prövar modellen med hud | `a_forged_skinned_model_is_refused_by_the_main_process` (vy-ipc) |
| 2. Renderaren prövar varje `BEND` | `spec_l_2_5_the_drawer_does_not_trust_a_bend` (vy-render) |
| 3. En lista över en miljon hörn böjs inte | `spec_l_3_1_a_list_past_the_vertices_bends_nothing` (vy-render) |
| 3. Budgeten räknar de böjda rutorna och hörnen | `spec_9_3_3_a_bend_is_charged_for_where_it_is_bent` (vy-render) |
| 3. Debiteringen | `spec_9_3_4_what_skin_and_bend_are_charged` (vy-runtime) |
| 4, 5. Reglerna, och grafikkortet inom gränsen | `spec_l_3_1_a_bend_is_its_mesh_with_the_vertices_bent` (vy-render), `gl_draws_a_bend_as_the_reference_does` (vy-shell, Xvfb) |
| 7. Versionen | `spec_l_1_1_a_1_8_module_may_not_import_dl_bend` (vy-runtime) |

## Vad som inte är prövat

- Grafikkortets väg på ett riktigt grafikkort. Den är prövad med Mesa llvmpipe under Xvfb. Med
  WebGL 2 i Chrome (SwiftShader) kompilerar och länkar de tre hörnprogrammen (granskning 0150),
  men inget av webbvisningens prov ritar en `BEND`.
- Hur böjningen på processorn för budgeten tar tid på referensdatorn. Budgeten böjer bara lägena,
  där den räknar rutorna, och referensen hela modellen bara när den ritar (granskning 0150, fynd
  3); det är linjärt i hörnen och bara gjort i en lista inom SPEC-D.4.3:s miljon hörn
  (`spec_l_3_1_a_list_past_the_vertices_bends_nothing`). I den här miljön tar lagret och budgeten
  för 15 `BEND` om 65 536 hörn på fyra leder i 1280 × 800 35,7 ms, mot 58,2 ms när lagret böjde
  allt (`docs/3d-lager/studio/README.md`, "Byggt").
