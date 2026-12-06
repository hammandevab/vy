# Hotanalys: muslåsning (`pointer_lock`, ABI 1.2)

Skriven av byggagenten före koden, som CLAUDE.md kräver för en ny ABI-import, och ändrad när
bilaga E skrevs. Ägaren sa den 5 december 2026 ja till att ABI 1.2 byggs. Den 6 december bad han
om Arena som ett spel i förstaperson på den publika servern och om en release av det som behövs.
Därför består ABI 1.2 bara av muslåsningen. Kanalen (`docs/reviews/hotanalys-kanal.md`) får
vänta till en senare minor-version. Den normativa texten är `SPEC.md` bilaga E.

I dag får en sida pekarens plats i fönstret och inget annat. När pekaren når fönstrets kant
slutar den röra sig, så en sida kan inte låta användaren se sig om med musen. Ett spel i
förstaperson behöver just det, och det ger importen.

## Vad

En import och två händelser, utan capability:

| | | |
| --- | --- | --- |
| Import 38 | `pointer_lock(on: i32) -> i32` | 1 ber om lås, 0 släpper |
| Händelse 11 | `POINTER_LOCK` | låset gäller, eller har släppts och varför (0–3) |
| Händelse 12 | `POINTER_DELTA` | hur musen har rört sig sedan förra gången, medan låset gäller |

Medan låset gäller syns ingen pekare och pekaren lämnar inte fönstret. Sidan får musens
rörelse i stället för pekarens plats: `POINTER_MOVE` skickas inte, men `POINTER_DELTA` gör det.
Knapparna skickas som förut, med sidans mitt som plats. Tab går till sidan. Övriga tangenter
skickas som förut, utom Escape.

Inget nytt lämnar sandboxen. Det enda nya som kommer in är rörelser som i dag stannar vid
fönstrets kant. Det nya klienten gör åt sidan är att **hålla kvar pekaren och dölja den**.

### Varför ingen capability

Utkastet hade en capability, `pointer_lock`. Bilaga E har ingen, av tre skäl:

- **Låset ger inget utanför sidan.** Princip 4 gäller det som når utanför ren beräkning och
  ritning: nätet, lagringen, urklippet och en finare klocka. Låset ändrar bara hur sidans egen
  inmatning kommer fram, som tangentbordsfokus, och användaren kommer alltid ur det.
- **Det som ska skydda användaren är gesten, Escape och klientens rad.** En capability som
  beviljas utan fråga, som `ime`, skulle inte skydda mer. Att fråga om den vore en ruta till
  för varje spel.
- **I begränsat läge nekas alla capabilities** (SPEC-7.4.3, SPEC-7.4.7). En sida vars utgivare
  inte är bekräftad i DNS, som Arena på den publika servern, kunde då aldrig låsa musen. Ett
  lås ger en okänd utgivare inget mer än en känd, så begränsat läge är inget skäl att neka det.

Låset begränsas i stället av de sju punkterna nedan.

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
   - *Ber om det.* `pointer_lock(1)` kräver en användargest inom en sekund, som
     `clipboard_read` (annars `E_GESTURE`, SPEC-E.2.1). Gesten måste också ha kommit efter det
     senaste släppet med Escape eller av klienten. En sida kan alltså inte låsa när den laddas,
     bara som svar på ett klick eller en tangent. Den kan inte heller låsa om med samma klick
     som den hade innan användaren släppte.
   - *Ser det.* Så länge låset gäller står det i adressfältet att musen är låst och att Esc
     släpper den (SPEC-E.2.5). Där kan sidan inte rita (SPEC-9.6.1).
   - *Kommer ur det.* Escape släpper alltid låset. Tangenten och dess släpp tar klienten själv:
     de når inte sidan, så sidan kan varken hindra dem eller svara på dem (SPEC-E.2.4). I
     fönstret prövar huvudprocessen Escape innan något skickas till fliken, så en flikprocess
     som har hängt sig håller inte kvar musen.
   - Låset släpps också när fönstret tappar fokus, när fliken döljs eller byts, och när sidan
     laddas om, navigerar, stängs eller stannar.
2. **Klick medan låset gäller går bara till sidan** (SPEC-E.2.3). Klientens egen yta tar inga
   klick då, så en påhittad pekare kan inte få användaren att trycka på något i adressfältet
   eller bland flikarna. Att rita något som liknar klientens yta kan sidan redan i dag, inom sin
   egen yta. Låset ger den inget mer, och raden om Esc står där sidan inte kan rita.
3. **Klienten frågar aldrig under ett lås.** Medan klienten väntar på ett svar från användaren
   ges inget lås. Ett lås som gäller släpps innan en fråga visas, och sidan får `b = 2`
   (SPEC-E.2.4). En fråga kan därför inte besvaras av ett klick som var menat för spelet.
4. **En rörelse per frame.** Klienten lägger ihop musens rörelse och lämnar summan i högst en
   `POINTER_DELTA` per frame (SPEC-E.2.3). Sidan ser alltså inte hur ofta musen rapporterar och
   får inga tider tätare än den redan har. Enheten är klientens egen: samma rörelse ger samma
   tal i samma klient på samma dator, och en sida som vill ha en viss känslighet låter
   användaren välja den. Handens rörelse i stort går inte att dölja för ett spel som styrs med
   den; det står under "Det som inte begränsas".
5. **Summan i stället för rapporterna** håller antalet händelser till en per frame, hur fort
   musen än rapporterar (samma regel som punkt 4). Varje händelse räknas mot sidans vanliga
   budget (SPEC-5.3.3).
6. **Bara den flik som visas, i ett fönster som har fokus,** kan få lås. I varje annat läge
   svarar klienten `POINTER_LOCK` med `b = 3`. Ett lås som gäller släpps när läget ändras
   (punkt 1).
7. **Huvudprocessen avgör** (SPEC-E.2.7). Fönstret finns i huvudprocessen, och där prövas mot
   vad huvudprocessen själv vet:
   - gesten: den egna klockan, och den gest huvudprocessen själv har levererat till fliken;
   - fokus;
   - att fliken visas;
   - att ingen fråga väntar.
   Flikprocessen kan be om lås, inte bestämma. En begäran som inte håller får `b = 3`, och den
   flikens runtime släpper fram svaret bara om sidan faktiskt har bett om lås.
8. **Musen är indata.** I headless- och konformansläge finns ingen mus. Där svarar
   `pointer_lock(1)` som i fönstret: `E_GESTURE` utan en gest bland fallets händelser, annars
   `OK` följt av `POINTER_LOCK` före nästa händelse. Rörelserna är fallets egna `POINTER_DELTA`,
   och fallets Escape släpper (SPEC-E.2.8). Samma fall ger samma display list (princip 5).

## Det som inte begränsas

- **Hur handen rör sig**, i en frames upplösning. Ett spel som styrs med musen ser det. Det gör
  också `POINTER_MOVE` i dag.
- **En sida som gör sig svår att lämna inom sin egen yta**: mörk bild, ingen synlig knapp.
  Escape och klientens rad om Esc är vad användaren har, och de räcker.
- **Tab under låset.** Medan låset gäller är Tab sidans (SPEC-E.2.6), så tangentbordets väg
  genom sidans fokus är stängd tills användaren trycker Escape. Efter det gäller SPEC-10.3.1
  som förut.
- **Helskärm** finns inte i 1.2. Fönstrets egna knappar finns kvar och nås med tangentbordet,
  eller med musen efter Escape.

## Test som bevisar begränsningen

| Hot | Test |
| --- | --- |
| 1 gest, ingen capability, nytt klick efter släpp | `spec_e_2_1_a_lock_needs_a_gesture_and_no_capability` (vy-runtime) |
| 1 ett svar per begäran, svar som sidan inte bad om tappas | `spec_e_2_2_each_request_has_one_answer` (vy-runtime) |
| 1 Escape och dold sida släpper, Escape når inte sidan | `spec_e_2_4_escape_and_hiding_let_go` (vy-runtime) |
| 1 klientens rad | `spec_e_2_5_the_chrome_says_the_mouse_is_locked` (vy-shell, chrome) |
| 2 klick och rörelse under lås | `spec_e_2_3_a_locked_mouse_moves_the_page_not_the_pointer` (vy-runtime) |
| 1, 3, 4, 6, 7 huvudprocessen: gest, fokus, flik, fråga, Escape, en rörelse per frame | `spec_e_2_7_the_main_process_decides_the_lock` (vy-shell) |
| Tab under lås | `spec_e_2_6_tab_is_the_page_s_under_a_lock` (vy-runtime) |
| 8 headless | `spec_e_2_8_a_case_locks_without_a_mouse` (vy-cli) |

## Nya beroenden

Inga. `winit` 0.30, som fönstret redan använder, kan låsa och dölja pekaren på Windows, macOS
och Wayland, och lämnar musens råa rörelse som `DeviceEvent::MouseMotion`. På X11 kan `winit`
inte låsa pekaren på en punkt. Där håller klienten den inom fönstret och ställer den i mitten
efter varje händelse. Det är klientens sak och syns inte i ABI:t. Kan fönstret varken låsa eller
hålla pekaren får sidan `b = 3`.

Det som inte går att pröva i CI är själva musen: ingen maskin där har en. Det prövas av ägaren i
ett provbygge.
