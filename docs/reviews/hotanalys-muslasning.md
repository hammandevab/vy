# Hotanalys: muslåsning (`pointer_lock`, ABI 1.2)

Skriven av byggagenten före någon kod, som CLAUDE.md kräver för en ny ABI-import. Ägaren sa den
5 december 2026 ja till att ABI 1.2 byggs. Ingen normativ text finns än: det som står här är vad
bilaga E ska säga, och testerna som nämns sist är inte skrivna. De kommer som ignorerade tester
i samma commit som bilagan.

I dag får en sida pekarens plats i fönstret och inget annat. När pekaren når fönstrets kant
slutar den röra sig, så en sida kan inte låta användaren se sig om med musen. Det är vad ett
spel i förstaperson behöver, och vad den här importen ger.

## Vad

En import, två händelser och en capability:

| | | |
| --- | --- | --- |
| Import 42 | `pointer_lock(on: i32) -> i32` | 1 ber om lås, 0 släpper |
| Händelse 11 | `POINTER_LOCK` | låset gäller, eller har släppts och varför |
| Händelse 12 | `POINTER_DELTA` | hur musen har rört sig sedan förra gången, medan låset gäller |
| Capability 7 | `pointer_lock` | står i manifestet och visas i adressfältet som de andra |

Medan låset gäller syns ingen pekare, pekaren lämnar inte fönstret, och sidan får musens
rörelse i stället för pekarens plats: `POINTER_MOVE` skickas inte, `POINTER_DELTA` skickas.
Knapparna skickas som förut. Tangentbordet berörs inte.

Inget nytt lämnar sandboxen. Det nya som kommer in är rörelser som i dag stannar vid fönstrets
kant. Det nya som klienten gör åt sidan är att **hålla kvar pekaren och dölja den**.

## Vem kan missbruka

1. **En sida som vill hålla användaren kvar.** Med pekaren låst och dold når användaren varken
   adressfältet, flikarna eller fönstrets stängknapp med musen. En sida som låser utan att bli
   ombedd, eller som låser igen så fort användaren har släppt, är en fälla.
2. **En sida som vill lura fram ett klick.** Med den riktiga pekaren dold kan sidan rita en egen,
   på ett annat ställe än där klicket hamnar, eller rita något som ser ut som klientens egna
   rutor och knappar.
3. **En sida som vill dölja vad klienten frågar om.** En fråga från klienten (en capability, en
   varning) som användaren inte kan peka på, eller som besvaras av ett klick som var menat för
   spelet.
4. **En sida som vill känna igen användaren på musen.** Rå rörelse med tät tidsupplösning
   avslöjar musens avsökningstakt och upplösning, och hur just den här handen rör sig.
5. **En sida som vill få klienten att arbeta för mycket.** En mus kan rapportera tusen gånger i
   sekunden eller mer; varje rapport som en händelse vore tusen anrop in i modulen.
6. **En sida i en flik som inte syns**, eller i ett fönster som inte har fokus, som tar musen
   från det användaren faktiskt gör.
7. **En övertagen flikprocess**, som ber huvudprocessen om lås utan att importens kontroller
   har gjorts.
8. **Olika utfall i olika körningar**, och en klient utan mus (headless, konformans).

## Hur begränsas det

1. **Användaren ber om det, ser det och kommer alltid ur det.**
   - *Ber om det.* `pointer_lock(1)` kräver capability `pointer_lock` (annars `E_DENIED`,
     SPEC-5.3.1; i begränsat läge alltid, SPEC-7.4.3) och en användargest inom en sekund, som
     `clipboard_read` (annars `E_GESTURE`, SPEC-5.2.12). En sida kan alltså inte låsa när den
     laddas, bara som svar på ett klick eller en tangent.
   - *Ser det.* Så länge låset gäller visar klienten i sin egen yta, som sidan inte kan rita
     över (SPEC-9.6.1), att musen är låst och att Esc släpper den.
   - *Kommer ur det.* Esc släpper alltid låset. Den tangenttryckningen tar klienten själv: den
     når inte sidan, så sidan kan varken hindra den eller svara på den. Efter att användaren har
     släppt låset krävs en ny gest, gjord efter släppet, för att låsa igen.
   - Låset släpps också när fönstret tappar fokus, när fliken döljs eller byts, när sidan
     laddas om eller navigerar, när capabilityn dras in, och när flikprocessen dör.
2. **Klick medan låset gäller går bara till sidan.** Klientens egen yta tar inga klick då, så
   en påhittad pekare kan inte få användaren att trycka på något i adressfältet eller bland
   flikarna. Att rita något som liknar klientens yta kan sidan redan i dag, inom sin egen yta;
   låset ger den inget mer, och texten om Esc står där sidan inte kan rita.
3. **Klienten frågar aldrig under ett lås.** Innan klienten visar en egen ruta som väntar på
   användaren släpper den låset, och sidan får veta att det släpptes. En ruta kan därför inte
   besvaras av ett klick som var menat för spelet.
4. **En rörelse per frame.** Klienten lägger ihop musens rörelse och lämnar summan som högst en
   `POINTER_DELTA` per frame. Sidan ser alltså inte hur ofta musen rapporterar, och får inga
   tider tätare än den redan har. Enheten är klientens egen: samma rörelse ger samma tal i
   samma klient på samma dator, och en sida som vill ha en viss känslighet låter användaren
   välja den. Handens rörelse i stort går inte att dölja för ett spel som ska styras med den;
   det står under "Det som inte begränsas".
5. **Summan i stället för rapporterna** (samma regel som punkt 4) håller antalet händelser till
   ett per frame, hur fort musen än rapporterar, och varje händelse går mot sidans vanliga
   budget (SPEC-5.3.3).
6. **Bara den flik som syns i fönstret som har fokus** kan få lås. I varje annat läge svarar
   importen `E_DENIED`, och ett lås som gäller släpps när läget ändras (punkt 1).
7. **Huvudprocessen avgör.** Fönstret finns i huvudprocessen, och det är den som prövar
   capabilityn, gesten, fokus och att fliken syns, mot vad den själv vet. Flikprocessen kan be,
   inte bestämma.
8. **Musen är indata.** I headless- och konformansläge finns ingen mus: `pointer_lock(1)`
   svarar som i fönstret (`E_DENIED` utan capability, `E_GESTURE` utan en gest bland fallets
   händelser, annars `OK` följt av `POINTER_LOCK`), och rörelserna är fallets egna händelser.
   Samma fall ger samma display list (princip 5).

## Det som inte begränsas

- **Hur handen rör sig**, i en frames upplösning. Ett spel som styrs med musen ser det; så är
  det också med `POINTER_MOVE` i dag.
- **En sida som gör sig svår att lämna inom sin egen yta**: mörk bild, ingen synlig knapp.
  Esc och klientens rad om Esc är vad användaren har, och de räcker.
- **Helskärm** finns inte i 1.2. Fönstrets egna knappar finns kvar och nås med tangentbordet,
  eller med musen efter Esc.

## Test som bevisar begränsningen

Testerna är inte skrivna. Namnen är de som bilaga E:s meningar ska bäras av.

| Hot | Test |
| --- | --- |
| 1 capability och gest | `spec_e_a_lock_needs_the_capability_and_a_gesture` |
| 1 Esc släpper och når inte sidan; ny gest efter släppet | `spec_e_esc_releases_the_lock_and_is_the_client_s_own`, `spec_e_a_lock_released_by_the_user_needs_a_new_gesture` |
| 1 klientens rad | `spec_e_the_client_says_that_the_mouse_is_locked` (guldbild av fönstret) |
| 1, 6 fokus, dold flik, navigering, indragen | `spec_e_the_lock_ends_with_focus_visibility_and_the_page` |
| 2 klick under lås | `spec_e_clicks_under_a_lock_go_to_the_page_only` |
| 3 klientens rutor | `spec_e_the_client_releases_the_lock_before_it_asks` |
| 4, 5 en rörelse per frame | `spec_e_one_delta_a_frame_however_fast_the_mouse_reports` |
| 7 övertagen flikprocess | `spec_e_the_main_process_decides_the_lock` |
| 8 headless | `spec_e_a_recorded_mouse_plays_the_same_every_time` |

## Nya beroenden

Inga. `winit` 0.30, som fönstret redan använder, låser och döljer pekaren och lämnar musens
rörelse, på Windows, macOS och Wayland. På X11 kan `winit` inte låsa pekaren på en punkt; där
håller klienten den inom fönstret och ställer den i mitten efter varje frame. Det är klientens
sak och syns inte i ABI:t. Det som inte går att pröva i CI är själva musen: ingen maskin där
har en. Det prövas av ägaren i ett provbygge.
