# PR #25 – helskärm i klientens fönster (SPEC-11.3.9)

Granskad: `cb1a2ac..9dfb2ec` på grenen `helskarm`, två commits: `spec:`-commiten som lägger till
SPEC-11.3.9 och koden. Jag skrev inte koden och har inte ändrat i den. Mina tester ligger i
`crates/vy-cli/src/review_0073.rs`: fjorton stycken, sju gröna och sju röda. Utanför den filen
har jag bara lagt till raden som tar in filen i `crates/vy-cli/src/lib.rs`.

**Dom.** Grenen kan slås ihop efter tre rättningar (fynd 1–3). Alla tre är små.

Det ändringen skulle göra har den gjort, och jag har försökt slå sönder det:

- **Ingen sida kan slå på eller av helskärm.** Inget en flikprocess kan säga och ingen tangent som
  sidan får ändrar den, varken på eller av. F11 är användarens överallt: under låset, med varje
  modifierare, i adressfältet och sökfältet, med inloggningen öppen och under en fråga.
- **Raderna viker bara när de ska.** Det krävs helskärm och låst mus. Med adressfältet,
  sökfältet, utvecklarverktygen, inloggningen eller en fråga öppen står raderna kvar.
- **Raderna kommer tillbaka på varje väg ut ur låset,** med knappen och fortfarande i helskärm.
- **Sidan kan inte rita över raden överst**, vid skala 1, 1,5 och 2. Inte heller där fönstret
  ritar sidan själv (GL-vägen), och raden följer med när ljudets märke kommer och går.
- **Inget fryst är rört.** Guldbilderna har ändrats bara där knappen står.

Före merge:

- **Fynd 1.** Sidan får inte veta att den har fått hela fönstret. I helskärm med låst mus blir
  fönstrets nedersta 78 punkter vita.
- **Fynd 2.** En lång värd tränger ut "musen är låst · Esc släpper" och ljudets märke ur raden
  överst. Är värden ännu längre visas den med sin början. Raden är det enda klienten visar medan
  raderna är borta.
- **Fynd 3.** Testgrinden är röd. Flikarnas nya bredd fäller ett test från granskning 0071. Det
  testet vaktar håller fortfarande; det är testets uppställning som måste ändras.

Bör rättas: fynd 4 (knappen hamnar utanför fönstret med många flikar). Ägarens beslut: fynd 5.
Små: fynd 6–8.

## Fynd

Mina röda tester är ignorerade, så att bygget är grönt. De körs med
`cargo test -p vy-cli --lib -- --ignored <namn>`. Jag har kört vart och ett i debug och sett det
falla av rätt skäl. Fynd 3 är ett befintligt test som inte är ignorerat.

**1 (måste före merge). Sidan får inte veta att den har hela fönstret.**

- När raderna viker växer sidans yta från 800×522 till 800×600. Sidan får ingen `vy_resize`:
  skalet skickar storleken bara när fönstret, zoomen, devtools eller fliken ändras.
- Sidan ritar alltså för 522 punkter, och fönstrets nedersta 78 punkter blir vita (sett i bild).
  Arena borde få samma vita rand i helskärm. Det har jag härlett, inte provat med Arena.
- Efter Escape får sidan ingen storlek heller, men då stämmer den gamla igen.
- Författarens test märker inget, för dess sida målar 12 000 punkter åt alla håll.
- Öppnas och stängs devtools (F12) under låset får sidan hela fönstret. Vägen finns alltså, den
  används bara inte när låset kommer och går.
- Rättning: skicka sidans storlek (`show_active`) när dess yta ändras.
- Rött test: `review_0073_the_page_is_told_it_has_the_whole_window`.

**2 (måste före merge). En lång värd tränger ut märkena, och längre värdar visas med sin början.**

- Raden kapas i slutet så att den får plats. En lång värd tränger först ut ljudets märke, sedan
  "Esc släpper" och sedan "musen är låst". Är den ännu längre blir raden bara namnets början.
- Vid 480 punkter ger `bank.example.com.secure-login.attacker.example` raden
  "bank.example.com.secure-login.attacker.example · musen är låst · Esc…". Där finns inget märke
  för ljudet, vad sidan än spelar.
- Vid 480 punkter ger `bank.example.com.secure-login.kundtjanst-och-support.attacker.example`
  raden "bank.example.com.secure-login.kundtjanst-och-support.attacker.exam…" (sett i bild). Den
  säger inget om låset eller ljudet, och namnet läses från början.
- Ett namn med ett led på 63 tecken, som DNS tillåter, tappar "låst · Esc släpper" vid 640
  punkter och ljudets märke vid 800. Ett namn på 250 tecken visas med sin början också vid 1 920.
- I testet är 37 av 106 rader fel: sju namn, fem bredder och tre lägen för ljudet, och en rad
  genom skalet.
- Det här håller inte de frysta meningarna SPEC-E.2.5 (att musen är låst och att Escape släpper
  den) och SPEC-F.2.8 (att sidan hörs). SPEC-11.3.8:s regel för namn gäller inte här heller:
  "aldrig namnets början, som vem som helst väljer". Medan raderna är borta är raden det enda
  som säger var användaren är.
- Rättning: kapa värden och inte raden. Visa värden med `host_tail`, som i frågorna, och låt
  märkena alltid stå hela.
- Rött test: `review_0073_the_line_names_a_long_host_by_its_end_and_keeps_its_marks`.

**3 (måste före merge). Testgrinden är röd: flikarnas nya bredd fäller ett test från 0071.**

- `review_0071_a_second_click_on_avbryt_is_not_a_click_on_what_lies_under` är inte ignorerat. Det
  var grönt i grindkörningen i morse och faller på grenen med "the cross lies under the button".
- Orsaken är att flikarna är smalare nu, för att lämna plats åt knappen. Vid 480 punkter med tre
  flikar ligger tredje flikens kryss inte längre under "Avbryt", och det förutsätter testet.
- Det testet vaktar håller fortfarande. Där ett kryss ligger under "Avbryt" (sex flikar vid 480
  och 800 punkter) stänger ett andra klick ingen flik.
- Noteringen säger att den nya bredden "bara [ändrar] flikar som redan är smalare än 184". Det
  stämmer för bredden, men flikarna flyttar sig också.
- Rättning: ändra testets uppställning till sex flikar. Koden behöver inte ändras.
- Rött test: det befintliga ovan. Mitt gröna test är
  `review_0073_a_second_click_on_avbryt_still_closes_no_tab`.

**4 (bör). Knappen hamnar utanför fönstret när flikarna är många.**

- Flikarna lämnar 96 punkter åt "+" och knappen, men varje flik tar 6 punkter till för
  mellanrummet efter sig. Med sex flikar skjuts knappen ut över kanten.
- Vid 800 punkter är knappen avkapad med sex flikar och helt borta med tio. Vid 1 920 punkter är
  den borta med tio flikar, som då är 182 punkter breda.
- Testet prövar varje bredd från 480 till 1 920 med så många flikar som får plats på 60 punkter
  vardera. I 383 av de fönstren ligger knappen helt eller delvis utanför, i 291 helt.
- Då finns bara F11 kvar. Ägaren bad om en väg ut "via menyn eller liknande", och på macOS tar
  systemet normalt F11 själv (inte prövat).
- Att "+" och flikarna själva hamnar utanför med många flikar är äldre än grenen. Knappen är ny.
- Rättning: räkna med mellanrummen när flikbredden räknas ut, och ge knappen sin plats först.
- Rött test: `review_0073_the_button_stands_in_the_window_whatever_the_tabs`.

**5 (ägarens beslut). Raden säger inte att sidan körs i begränsat läge.**

- I adressraden står "begränsat läge" för en sida utan giltig signatur (SPEC-7.4.3). Det gäller
  också en sida vars utgivare inte är bekräftad (SPEC-7.4.7).
- Medan raderna är borta står bara "spel.example · musen är låst · Esc släpper". En sådan sida ser
  då ut som en signerad sida från samma värd. Sandlådans märke och "3D: behöver grafikkort"
  syns inte heller (läst).
- SPEC-11.3.9 räknar upp vad raden ska säga, och begränsat läge finns inte med. Koden gör alltså
  som specen.
- Beslut: ska raden säga det, eller räcker det att Escape tar tillbaka raderna?
- Rött test: `review_0073_the_line_says_restricted_mode_as_the_row_does`.

**6 (liten). En F11 som fönstersystemet hittar på slår på helskärm.**

- När fönstret får fokus hittar winit på ett tryck för varje tangent som hålls nere. Skalet gör
  inga kommandon av sådana tryck (granskning 0056:2): ett påhittat Ctrl+L gör ingenting. Ett
  påhittat F11 slår däremot på helskärm.
- Det händer när F11 hålls nere medan fönstret får fokus. Om fönstersystemet flyttar fokus när
  fönstret går till helskärm kan det slå tillbaka direkt (inte prövat).
- F5 och F12 beter sig likadant, och det är äldre än grenen.
- Rött test: `review_0073_a_made_up_f11_is_no_press_of_the_user`.

**7 (liten; äldre än grenen). En länks adress står över sidan medan musen är låst.**

- Skalet minns var pekaren stod när låset kom. När sidan skickar nya länkar slås de upp där, och
  skalets ruta längst ner visar adressen sidan valde, till exempel `vy://bank.example/konto`
  (sett i bild). Ingen pekare syns, och ingen adressrad står bredvid att jämföra med.
- Utan helskärm händer samma sak under låset. Sidan kan måla en likadan ruta själv, men det
  skalet ritar ska inte säga något som sidan har valt.
- Rättning: visa ingen länkadress medan musen är låst.
- Rött test: `review_0073_no_link_address_stands_over_a_page_with_the_whole_window`.

**8 (liten; äldre än grenen). Sidan kan lägga inmatningsmetodens ruta över raden.**

- Skalet tar platsen där sidan skriver med en inmatningsmetod (`ime_begin`) som sidan anger den,
  också utanför sidans yta. Medan raderna är borta kan sidan lägga platsen över raden överst, och
  med raderna kvar över adressraden.
- Systemet ritar sitt fönster med förslag där, över allt annat. Det sker bara när användaren
  skriver med en inmatningsmetod. Jag har prövat skalets rektangel, inte en riktig
  inmatningsmetod.
- Rättning: klipp platsen till sidans yta, utanför raden.
- Rött test: `review_0073_the_page_composes_in_its_own_area_and_not_on_the_line`.

**Smått.**

- När F11 släpps får sidan ett `KEY_UP` utan något `KEY_DOWN` före. F5 och F12 gör likadant sedan
  förut. Det syns i sidans logg.
- Raderna viker så snart skalet ger låset, innan fönstret håller pekaren. Byts fliken släpps
  låset först när fönstret har gått igenom händelsen (`pointer_locked`), och fram till dess skulle
  raden visa den nya flikens värd. I fönstret sker det alltid före nästa bild (läst).
- Koden kräver också att beskedet om Ctrl+W inte står. Specen nämner inte det villkoret, men det
  är ofarligt.
- Lämnar systemet helskärmen på egen hand tror Vy att fönstret fortfarande är i helskärm. Det
  säger författaren själv. Raderna viker då under låset i ett vanligt fönster.
- Under låset är Ctrl+L, Ctrl+F, Ctrl+T, Ctrl+W och Ctrl+Tab sidans (SPEC-F.3.1, fryst), så de
  tar inte tillbaka raderna. Escape, F5, F12 och Cmd-tangenterna gör det. Så ska det vara, men
  den som provar med Ctrl ser ingenting hända.

## Det ägaren bör veta

- **Medan raderna är borta äger sidan varje punkt utom raden.** Den kan rita Vys flikrad och
  adressrad med en annan adress, och en egen pekare. Musen är låst, så ett klick där går till
  sidan, och tangenterna gör det också. Det enda som visar något annat är raden överst, mitt i den
  falska flikraden. Så är helskärmen tänkt (noteringen förklarar varför), och därför måste fynd 2
  rättas.
- **Ingen har sett helskärmen i ett riktigt fönster.** Fynd 1 hade synts direkt i Arena.
- **`vy-shell` har 3 402 tokens kvar** (jag räknade samma som författaren). Rättningarna av fynd
  1, 2 och 4 är några rader var och bör rymmas där.

## Prövat och i ordning

**Vad ändrades.** F11 och en knapp längst till höger i flikraden slår på och av helskärm. I
helskärm, medan musen är låst och skalet inte har något eget öppet, viker flikraden och
adressraden. Sidan ritas då i hela fönstret, med en rad överst som säger sidans värd, låset och
ljudet. Flikarna har blivit smalare för att lämna plats åt knappen.

**Spec-id som berörs.** Ny: SPEC-11.3.9. Berörda: SPEC-9.6.1, SPEC-11.3.7, SPEC-11.3.8 och
SPEC-5.1.4 (fynd 1), och de frysta SPEC-E.2.4, SPEC-E.2.5, SPEC-F.2.8 och SPEC-F.3.1.
`tools/spec_trace.py`: 218 av 218.

**Risk.** En sida får hela skärmen, och raden överst är det enda som säger vilken. Fynd 2 är
risken. Fynd 1 är det ägaren märker först.

**Bevis.** Allt nedan har jag kört själv, med mina tester inräknade:

- `vy-shell`: 165 gröna och 2 ignorerade (äldre).
- `vy-cli`, utom budgettesterna och konformanstesterna: 109 gröna och 1 rött (fynd 3). 9 är
  ignorerade: sju mina och två äldre om SPEC-13.1.4. Testerna av det frysta och av SPEC-12.3.1
  är med och gröna.
- Mina fjorton tester: 7 gröna och 7 ignorerade och röda, körda i debug.
- `cargo fmt --all --check` och `cargo clippy -p vy-shell -p vy-cli --all-targets -- -D warnings`:
  rena.
- Guldbilderna: alla sex av skalet ändras, och bara i knappens ruta på 26×24 punkter (jämfört med
  `cb1a2ac` med ett skript). Flikarna i dem är lika breda som förut. Sviten har jag inte kört.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny import. Ingen hotanalys skrevs. Raden överst är grenens svar på vad en sida
med hela skärmen kan göra, och fynd 2 och 5 gäller den.

| Det jag skulle pröva | Vad jag fann |
| --- | --- |
| 1 Sidan och raderna | Ingen sida slår på eller av helskärm. Jag prövade lås och släpp, länkar, inmatningsplats, fokus, logg, urklipp och navigering, och varje tangent från A med och utan Ctrl under låset. Raderna viker bara med låst mus, och aldrig efter enbart ett tryck eller en begäran utan tryck. F11 går aldrig till sidan som `KEY_DOWN`, och ett nedhållet F11 räknas som ett tryck. Kvar: fynd 6. |
| 2 Raden överst | Den står mitt i överkanten med värden, "en fil" för en fil och värden med port. Sidan målar inte en punkt av den, och utanför den är varje punkt sidans, vid skala 1, 1,5 och 2. GL-vägen ger samma rad, och resten av bilden är genomskinlig. En ny bild från sidan lämnar skalets bild orörd med raden kvar, och raden ritas om när ljudet börjar och när Ctrl+M tystar. Kvar: fynd 2, 5, 7 och 8. |
| 3 Klick och tangenter | Under låset går tangenterna bara till sidan, och klicken gör det som förut (läst). Sökning, devtools och inloggning tar tillbaka raderna. Zoom med Ctrl är sidans under låset (SPEC-F.3.1, läst). Markeringen har jag inte prövat. Kvar: fynd 1 (storleken) och 7 (länkens adress). |
| 4 Vägarna tillbaka | Escape, sidan som släpper själv, tappat fokus, F5, en sida som stannar, Cmd+L, Cmd+T, Cmd+Tab, Cmd+W och en fråga (författarens test) tar tillbaka raderna, med knappen och kvar i helskärm. Ljudets märke står i raden så länge det får plats (fynd 2). |
| 5 Knappen | Den slår på och av vid 480 med en flik, och den syns i alla guldbilder. Kvar: fynd 4, och fynd 3 som den nya flikbredden orsakade. |
| 6 Specen mot koden | Inget fryst är rört: `docs/SPEC-fryst.txt`, `docs/ABI-1.0.md`–`ABI-1.4.md`, `crates/vy-abi` och `conformance/` utom de sex bilderna har ingen diff, och `SPEC.md` har bara den nya meningen. "Sidan får hela fönstret" håller inte (fynd 1), och inte heller "längst till höger" (fynd 4). Att ingen sida kan slå på helskärm hade inget test förut; nu har det ett. |
| 7 Storleken | 396 598 tokens för `crates/vy-shell` med `SPEC.md` och `CLAUDE.md`, alltså 3 402 kvar. Före grenen var det 5 189 kvar. |

## Det jag inte prövade

- Ett riktigt fönster (`set_fullscreen`) på Windows, Linux och macOS, och GL-vägen i ett riktigt
  fönster. Allt är kört i skalets modell utan fönster.
- Arena i helskärm. Fynd 1 har jag härlett för Arena, inte provat där.
- En riktig inmatningsmetod, och F11 medan den skriver.
- En markering i sidan som står kvar när raderna viker.
- Att systemet lämnar helskärm eller flyttar fokus när fönstret går dit (fynd 6).
- Fler skärmar, och skärmar med andra skalor än fönstrets.
- En flikprocess som dör under låset. Jag har läst att låset då släpps när fönstret går igenom
  händelsen.
- Release-bygget, hela grinden (`cargo test --workspace`, konformanssviten, budgettesterna,
  modulerna, GL-testerna, prestandan) och `vy-shell`:s integrationstester.

## Mina tester

De sju röda står under sina fynd. De sju gröna:

| Test | Vad det visar |
| --- | --- |
| `review_0073_no_page_turns_full_screen_on_or_off` | inget en flikprocess säger och ingen tangent som sidan får slår på eller av helskärm; F11 går aldrig till sidan som `KEY_DOWN` |
| `review_0073_f11_is_the_users_wherever_the_keys_are` | F11 slår på och av under låset, med sex sorters modifierare, i adressfältet och sökfältet, med inloggningen öppen och under en fråga; ett nedhållet F11 räknas en gång |
| `review_0073_only_the_lock_in_full_screen_takes_the_rows_away` | inte utan helskärm, inte utan lås och inte efter en begäran utan tryck; Cmd+L, Cmd+F, F12, inloggningen och sökfältet tar tillbaka raderna |
| `review_0073_every_way_out_brings_the_rows_back` | nio vägar ut ur låset ger raderna och knappen och lämnar fönstret i helskärm; Ctrl-tangenterna under låset går till sidan |
| `review_0073_the_line_stands_over_the_page_on_both_paths` | raden står över sidan, och allt utanför den är sidans, vid tre skalor och på båda vägarna; den orörda bilden behåller raden; ljudet och tystnaden står i raden; fil och port |
| `review_0073_the_button_turns_full_screen_on_and_off` | knappen slår på och av; med upp till tre flikar är de lika breda som förut från 648 punkter |
| `review_0073_a_second_click_on_avbryt_still_closes_no_tab` | det som granskning 0071:8 vaktar håller med de nya flikbredderna |

**Rekommendation.** Merge efter fynd 1–3. Fynd 4 rättas före nästa provbygge. Fynd 5 avgör
ägaren. Fynd 6–8 kan rättas när som helst.
