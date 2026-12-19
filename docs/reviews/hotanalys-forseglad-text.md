# Hotanalys – förseglad text (`msg_hold`, `msg_measure`, `dl_letter`, `sem_letter`, `msg_talk`, `dl_compose`, `dl_find`, `msg_forward`, `msg_copy`, `msg_drop`, förslag till ABI 1.8)

Skriven av den som föreslår importerna, före all kod, som CLAUDE.md kräver för en ny ABI-import.
Förslaget står i `docs/brev/bilaga-K-forslag.md`, bakgrunden i `docs/brev/README.md` (beslut 3,
leveranssteg 2) och hoten mot Brev i stort i `docs/reviews/hotanalys-brev.md`, där punkt 15 skisserar
det här. Steg 2 byggs nu: ägaren sade ja den 16 december 2026 (beslut 22). Ägarbesluten som nämns
(22–35) står sist i förslaget, och alla är tagna samma dag: 22 av ägaren, 23 och 24–35 av ägarens
ombud enligt rekommendationen. 23, nyttolastens art, är byggt i bilaga J.

Läget: steg 1 och 1b är byggda och slås ihop med main; den externa kryptogranskningen görs före en
publik lansering (beslut 4 och 19, ändrade av ägaren den 16 december 2026). Steg 2 ändrar ingenting
i kryptografin. Det flyttar texten ut ur sidan.

## Vad

Tio importer, nummer 52–61, tre händelser, 23–25, och tre opkoder, 0x12–0x14 (numren gäller om ABI
1.7 inte får fler innan den fryses). Ingen ny capability: de gäller en *förseglad* sida, en som har
`messaging` och i sitt manifest har bett om `sealed`.

- `msg_hold(ptr, len)`: sidan lämnar ett kuvert och får vem det är från och ett *handtag*, ett `i32`
  den inte kan läsa något ur, i stället för texten. Sidans egen data (art 1, beslut 23) får den som
  förut.
- `msg_measure(letter, w, look)`: höjden av brevets text vid en bredd, avrundad nedåt till 64
  logiska pixlar och minst 192, i en av klientens fyra fasta stilar (`look`); högst fyra sådana par
  per brev. Svaret kommer som `MSG_SIZE`.
- `dl_letter(letter, x, y, w, look, color, flags)` lägger opkoden `LETTER` i listan. Klienten ritar
  texten där, ur sitt eget förråd i fönstrets process, i den fasta stilen och sidans färg.
- `sem_letter(node_id, letter)`: en nod i sidans semantiska träd får brevets text, men bara i det träd
  klienten lämnar till systemet.
- `msg_talk(ptr, len)`: ett *samtal*, ett handtag för en mottagare som användaren har sagt ja till.
- `dl_compose(talk, node_id, x, y, w, h, look, color, max)` lägger klientens skrivruta i sidans yta
  (`COMPOSE`). Användarens tangenter går till klienten. Enter förseglar texten, och sidan får
  kuverten och ett handtag för det skickade (`MSG_SENT`).
- `dl_find(node_id, x, y, w, h, look, color)` lägger klientens sökruta i sidans yta (`FIND`). Sidan får
  bara `MSG_SHOW` för den träff användaren går till.
- `msg_forward(letter, talk)`, `msg_copy(letter)` och `msg_drop(handle)`: vidarebefordra efter ett ja
  i klientens rad, kopiera till urklippet efter ett tryck, släppa ett handtag.

För en förseglad origin nekar klienten klartextformerna i bilaga J, `msg_open` och `msg_seal` med
text, också för senare versioner av sidan, tills användaren själv ändrar det (SPEC-K.2.1, beslut 24).

## Vem kan missbruka

1. **Sidan själv i en elak version**, eller en annan sida på samma origin, som vill läsa breven, det
   användaren skriver eller det användaren söker efter, eller skicka text i användarens namn.
2. **Sidan genom mått och tid**: vill räkna ut texten ur höjder, ur hur lång tid ett svar tar, ur
   rasteriseringens budget, ur när bilder ritas och hur lång tid de tar, eller ur när användaren
   trycker en tangent, som syns i sidans `dt_ms` och `now_ms` om klientens omritning fördröjer sidans
   bilder (skrivtakt räcker för att gissa ord).
3. **En äldre eller elak version av sidan som ber om klartext**, eller en sida som slutar be om
   `sealed`, för att få texten den vägen (nedgradering).
4. **Sidan genom urklippet**: kopierar ett brev med klientens hjälp och läser tillbaka det.
5. **Sidan genom vidarebefordran**: skickar breven till ett konto den har, som användaren kanske har
   ett samtal med.
6. **Sidan genom sökningen**: frågar efter ord och ser vilka brev som träffas.
7. **Sidan genom det semantiska trädet**: läser texten där skärmläsaren får den.
8. **En flikprocess som tagits över** (sandlådan har ett hål): vill läsa texterna i processen, mäta fler
   bredder, få tangenterna eller rita med andra värden än sidan fick.
9. **En elak motpart**: skickar en text som får klientens del att arbeta länge, vilseledande
   Unicode, eller text som ser ut som klientens egen yta.
10. **Sidans eget typsnitt**, en resurs i paketet (SPEC-4.1.5): ett typsnitt bestämmer hur text blir
    glyfer, och glyfernas bredd bestämmer höjden sidan får av `msg_measure`.
11. **Andra program på datorn** genom systemets tillgänglighets-API.
12. **Den som spelar in eller felsöker** med devtools.
13. **Användaren själv**, som kopierar ett brev och klistrar in det i sidans eget fält.
14. **Sidan som visar falska brev**: ritar text som ser ut som ett förseglat brev.
15. **Den som kör sviten**: ett fall har texter och nycklar i klartext.

## Hur begränsas det

1. **Texten kommer aldrig in i sidan** (SPEC-K.2.13). Ett brevs text, utkastet i skrivrutan och
   frågan i sökrutan finns bara i fönstrets process, där plånbokens nycklar finns. Sidan får handtag,
   höjder och kuvert. `LETTER` bär handtaget, och fönstrets process ritar texten ur sitt eget förråd;
   modulen ritar inga pixlar och ser inga (SPEC-6.1.1). Text av art 0 görs bara i klientens skrivruta
   och när användaren vidarebefordrar ett brev som användaren själv har skrivit. Ett brev från ett annat konto
   vidarebefordras som art 2, med det konto det först var från, och mottagarens klient visar det med
   raden "Vidarebefordrat från {namn}@{tjänst}" först, som sidan inte kan ta bort (SPEC-K.2.16,
   granskning 0142, fynd 8). Det första kontot är avsändarens uppgift och inget som någon har gått i
   god för: klienten prövar bara att det har den form ett certifikat ger, ett namn och en värd, och
   ett brev av art 2 utan den formen öppnas inte och ändrar ingenting, så att avsändaren inte kan
   skriva vad som helst i klientens rad (fynd B). Vidarebefordras det igen nämner frågan också det
   konto som skickade det. Sidan kan alltså inte skicka text i användarens namn som användarens egen;
   den kan skicka sin egen data, art 1, som mottagarens klient aldrig ritar som ett brev och alltid
   lämnar till sidan (beslut 23). En äldre klient utan art 2 öppnar inte en vidarebefordran alls. Det som är kvar: sidan vet vem som skriver, när, hur långt i block om 160 byte och hur högt,
   eftersom den håller samtalen och skickar kuverten.
   Rutan har tangenterna från det att användaren gav den fokus tills användaren flyttar fokus med
   Tab eller ett tryck utanför den, eller lämnar sidan (SPEC-K.4.1, beslut 38). En sida som slutar
   binda rutan, tar bort noden eller ritar en egen ruta på samma ställe medan användaren skriver får
   alltså inget: texten hamnar i samtalets utkast. Binder sidan noden med fokus till en annan ruta,
   för ett annat samtal eller för sökningen, får den rutan tangenterna; sidan får ingen text, och
   märket står kvar (granskning 0134, fynd 5). Resten av det användaren skriver hamnar då i det
   samtalets utkast, och Enter skickar det till dess mottagare, ett konto som användaren redan har
   sagt ja till (SPEC-K.2.7; granskning 0135, fynd 4). Fönstrets process går efter de tangenter och tryck
   den själv gav sidan, inte efter vad flikprocessen säger om fokus (granskning 0116, fynd 3).
   Ett tryck inom rutan medan den har tangenterna är klientens: fönstret ger det inte till sidan
   och räknar det inte som sidans tryck, som körmiljön inte heller gör, så en övertagen flik kan
   inte be om en kopia på det (granskning 0134, fynd 6).
   Sidan kan lämna sig själv med `navigate`, som inte kräver något tryck. Då försvinner rutan, det
   som stod i den och märket med sidan, men tangenterna följer inte med: nästa sida i fliken får
   ingen tangent utom Tab och ingen text förrän användaren har tryckt i den eller tryckt Tab där
   (SPEC-K.4.1, granskning 0135, fynd 4). Det användaren fortsätter att skriva hamnar alltså
   ingenstans, och sidan får inte texten i rutan. Men bara till användarens nästa tryck: sidan ser
   pekaren och kan lämna sig själv strax före ett tryck den väntar sig, och efter det trycket har
   nästa sida tangenterna. Då är det märket som skyddar, som mot en falsk ruta (punkt 14).
2. **Mått och tid läcker lite, och mätbart** (SPEC-K.2.4, SPEC-K.3.4, SPEC-K.2.14).
   - *Höjd*: högst fyra par av bredd och fast stil per brev, bredden i steg om 64 logiska pixlar och
     minst 192. Stilen är en av klientens fyra (rollen `ui`, 14 till 24 pixlar, beslut 35), aldrig
     sidans typsnitt, storlek eller vikt (punkt 10). Det sidan lär sig är antalet rader vid fyra
     bredder: längden i steg om en rad, minst omkring 16 tecken i den största stilen, och något om var
     långa ord bryter raderna. Det kan sidan inte rikta mot ett visst ord. Ett brev ritas bara vid ett
     mätt par, och fönstrets process räknar paren själv.
   - *Rasterisering*: en `LETTER`, `COMPOSE` eller `FIND` kostar som en rektangel av sin ruta,
     vad texten än är, så `BUDGET` säger ingenting om glyferna. Två brev med samma höjd ger samma
     lista och samma kostnad.
   - *Ritningens tid*: glyferna rastreras i fönstrets process, och en dyr glyf skulle synas i sidans
     bildtakt. Klienten lägger ut och rastrerar en text när paret mäts, utanför sidans frame, och
     ritar sedan en `LETTER` ur det, så att den tar tiden för sin ruta i varje bild (SPEC-K.3.4).
     Typsnittet är klientens (punkt 10), så sidan kan inte välja glyfer som är dyra just för ett ord.
   - *Svarstid*: `MSG_SIZE` och svaret på `msg_hold` lämnas tidigast före nästa `vy_frame`, så att
     tiden en utläggning tar syns i hela bilder, inte i millisekunder. En text är högst 32 KiB, och
     den längsta tar under en bild att lägga ut.
   - *Skrivande*: klienten ritar om skrivrutan utan att anropa sidan (SPEC-K.3.2), så ingen
     `vy_frame` och ingen händelse följer av en tangent. Omritningen görs bara i de bilder fönstret
     ändå visar, aldrig i en egen, så sidans `vy_frame` kommer vid samma tider och med samma `dt_ms`
     och `now_ms` som om ingen skrev (`typing_does_not_change_the_pages_frame_times`). En tangent som
     gör en bild långsammare kan ändå flytta nästa bild; det är vad testet ska fånga.
   Det som är kvar: höjden vid fyra bredder; att ett mycket långt brev kan ta mer än en bild att lägga
   ut; och när användaren skickar, eftersom sidan får kuvertet.
3. **En förseglad origin förblir förseglad** (SPEC-K.2.1, beslut 24). När en sida med `sealed` har
   körts minns klienten det för origin, och `msg_open` och `msg_seal` med text svarar `E_DENIED` till
   varje sida därifrån, också en senare version som inte ber om `sealed`. Bara användaren tar bort det,
   i klientens inställningar. En äldre klient utan bilaga K vet inget om det, och användaren av en
   sådan har inget skydd mot sidan; det är steg 1:s läge.
4. **Urklippet**: en förseglad sida kan inte få `clipboard` (SPEC-8.2.7), så den kan inte läsa
   tillbaka det `msg_copy` eller användarens Ctrl+C lade där. `msg_copy` kräver ett oanvänt tryck inom
   1 s, och klienten frågar i sin rad varje gång, som för vidarebefordran: texten läggs i urklippet
   först efter användarens ja, och sidan får inget svar på anropet (SPEC-K.2.11, beslut 37).
   Fönstrets process prövar trycket själv mot det användaren gav sidan, inte mot det flikprocessen
   säger (SPEC-K.2.13, granskning 0116, fynd 1). Inte heller genom en inklistring: en text som
   fönstret har lagt i urklippet ur ett brev ges aldrig till någon sida, vilken origin den än har
   (SPEC-K.2.11, beslut 40). Den ges inte som `TEXT_INPUT` när användaren trycker Ctrl+V utanför
   klientens ruta (granskning 0116, fynd 2), inte som urklippet till en sida med `clipboard`, också
   en annan sajts (granskning 0134, fynd 3), och inte som text som inmatningsmetoden lämnar, till
   exempel ur urklippshistoriken i fcitx5 på Linux (granskning 0134, fynd 2). Den skulle annars föra
   texten bakom ett handtag in i en sida, som SPEC-K.2.13 säger aldrig sker. Användaren kan klistra
   in den i klientens skrivruta och i andra program. När fönstret håller tillbaka en inklistring
   eller en text från inmatningsmetoden står "Vy klistrar inte in ett kopierat brev i en sida" i
   adressfältet i fyra sekunder, så att användaren vet varför inget hände (SPEC-11.3.13,
   granskning 0135, fynd 3). Fönstret minns kontrollsumman (SHA-256) av de
   senaste 4 096 texterna det kopierat, bara i minnet, också det användaren har markerat i ett
   brev och kopierat med Ctrl+C (SPEC-K.4.3).
   Markeringen är användarens egen och frågar inte (beslut 37), så den hålls till det användaren
   ser (granskning 0142, fynd 2 och 3): bara ett brev med flaggan och en alfa på minst 128 går att
   markera, och både trycket och dragets slut hålls inom den del som sidans klipp låter synas.
   Klienten ritar markeringen över allt sidan har ritat, så en sida som täcker ett brev med en
   egen yta täcker inte markeringen, och efter Ctrl+C står "Kopierat ur ett brev" i adressfältet
   en stund. Efter ett tryck i ett sådant brev är Ctrl+C klientens, trycket och släppet av C, vad
   markeringen än innehåller, så sidan lär sig inget av tangenterna om var texten slutar (fynd 4);
   att den fick trycket i brevet vet den ändå. Ctrl+X är sidans, och ett C som sidan redan har sett
   gå ned får den också se gå upp (fynd C). Flyttar sidan brevet ur sitt klipp medan användaren
   drar tar markeringen slut, och klipp som inte är tal gör brevet omöjligt att markera (fynd A). Det som är kvar: i ett brev på
   flera rader under ett klipp som döljer en del av varje rad kan en markering mellan två synliga
   punkter ta med text som är dold vid sidan av; markeringen syns, och raden säger att den
   kopierades.
   Det som är kvar:
   - Efter ett ja ligger texten i systemets urklipp och dess historik, där andra program kan läsa
     den, och frågan säger det.
   - Sidan får aldrig texten, men den kan sluta sig till två saker: att klienten frågade och vad
     användaren svarade (granskning 0134, fynd 1, och 0135, fynd 1). Har den musen låst släpps
     låset när frågan kommer, med `POINTER_LOCK` (SPEC-11.3.8, SPEC-E.2.4): då vet den att
     klienten frågade. Låset ges inte medan frågan visas (SPEC-E.2.2), så en sida som ber om det
     igen inom sin sekund efter ett tryck ser när frågan stängdes, och om den stängdes före 0,7 s
     var svaret nej. Och efter ett ja ger en Ctrl+V i sidan `KEY_UP` för V men ingen `TEXT_INPUT`:
     då kan den gissa att användaren sade ja. Varje annan sida kan på samma sätt se att urklippet
     håller något som den inte får, som om urklippet vore tomt. Det är några bitar, aldrig text.
   - Text som inmatningsmetoden lämnar och som användaren ser som ett tecken prövas inte, för det
     är vad en tangent eller en emojiväljare ger, och användaren ska kunna skriva det tecknet
     (granskning 0135, fynd 3, och 0140, fynd 3). Det är högst tio Unicode-tecken: ett tecken med
     accenter efter sig; högst en variantväljare direkt efter ett tecken; en hudfärg direkt efter en
     bild; taggar bara efter en svart flagga, som i Skottlands flagga; bilder fogade med ZWJ, som en
     familj; eller en flagga av två regionsbokstäver. Bilder är U+2600–27BF, U+2B1B–2B55 och
     U+1F000–1FAFF, så pilar, matematiska tecken och punktskrift fogas inte. Ett brev på ett sådant
     tecken kan alltså nå en sida ur inmatningsmetodens historik. Ett kort brev på två tecken, som 好的, hålls
     tillbaka också när inmatningsmetoden lämnar det i ett stycke, och raden säger det.
   - Listan glöms när Vy startas om, men urklippet finns kvar. Ett brev som ligger kvar där kan då
     klistras in i en sida (granskning 0134, fynd 4, i backloggen). SPEC-K.2.11 lovar därför bara
     det som klienten har kopierat sedan den startade (granskning 0135, fynd 2).
5. **Vidarebefordran frågar varje gång** i klientens rad, med det konto brevet först var från och
   det konto det skulle gå till, vart och ett med namn och ID-tjänst, och att mottagaren får det
   som vidarebefordrat (SPEC-K.2.10, SPEC-11.3.13, beslut 28; granskning 0142, fynd 1). Ett nytt
   samtal kräver redan ett ja för ett nytt konto (SPEC-K.2.7). Sidan kan alltså inte skicka ett
   brev någonstans utan att användaren läser vart, också när två konton har samma namn hos två
   tjänster. Fönstret prövar trycket själv (fynd 7). Efter tre nej i samma instans frågar klienten
   inte mer och svarar `E_DENIED` tills sidan laddas om, så att sidan inte kan nöta ner användaren
   med en fråga per tryck (fynd 9).
6. **Sökningen är användarens**: frågan skrivs i klientens sökruta, och sidan får bara `MSG_SHOW` för
   den träff användaren stegar till, med träffens höjd i brevet (SPEC-K.2.9). Sidan väljer inte vad som
   söks och kan inte fråga "finns ordet X". Det som läcker: att användaren gick till ett visst brev, och
   ungefär på vilken rad, utan att sidan vet vad som söktes.
7. **Det semantiska trädet**: klienten lägger texten i det träd den lämnar till systemet, efter att
   sidans träd har kommit över till fönstrets process (SPEC-K.5.1). Sidans eget träd har ingen text för
   de noderna, och ingen import ger sidan något ur klientens träd.
8. **En övertagen flikprocess kan be, aldrig göra** (SPEC-K.2.13, som SPEC-J.2.7). Den har aldrig
   texten. Fönstrets process räknar måtten, tar tangenterna innan de skickas vidare, frågar i sin rad
   och ritar `LETTER` bara med sin egen höjd (SPEC-K.3.1). En övertagen flikprocess kan som mest göra
   det dess sida fick göra.
9. **En elak motpart** når inte längre än förut: texten är högst 32 KiB och läggs ut med tak för tid
   och rader i klientens del. Unicode ritas med samma textformning som all text, och styrtecken för
   riktning kan inte flytta texten ut ur sin ruta, eftersom den klipps (SPEC-K.3.1). Länkar är inte
   klickbara i steg 2 (beslut 29), och klientens rad kan ingen text rita i (SPEC-9.6.1).
10. **Sidans typsnitt rör aldrig en förseglad text** (SPEC-K.2.4, beslut 35). Ett typsnitt har en väg
    ut, och det är måttet: det bestämmer hur text blir glyfer och hur breda de är. Ett typsnitt där
    alla glyfer saknar bredd utom en ligatur för "lösenord" gör höjden till ett ja eller nej om ordet
    finns, fyra frågor per brev, och det är just det sökrutan ska hindra (granskning 0111, fynd 3;
    förslaget sade förut att ett typsnitt "har ingen väg ut", och det var fel). Därför läggs förseglad
    text ut och ritas bara i klientens fasta stilar: rollen `ui` med `emoji` som reserv, vikten 400 och
    storleken 14, 16, 20 eller 24 logiska pixlar. `mono` är inte en av dem, eftersom lika breda tecken
    vid smala bredder gör höjden till ett räkneverk för tecken. Sidan väljer storleken och färgen;
    färgen ändrar inga mått. Skrivrutan och sökrutan ritas i samma fasta stilar.
11. **Andra program på datorn** som har rätt att läsa tillgänglighetsträdet kan läsa förseglad text,
    som all annan text i alla program. Signal är likadant. Klienten säger det i sina inställningar
    (beslut 32).
12. **Devtools** spelar in handtag och höjder och aldrig text, och uppspelningen ritar förseglad text som
    tomma rutor (SPEC-9.5.7, beslut 33). Ingen text hamnar i en fil.
13. **Användaren själv** kan kopiera ett brev och klistra in det i ett fält som sidan har ritat. Ett
    brev som klienten kopierade klistras inte in i någon sida (punkt 4, beslut 40); en text
    användaren har ändrat, eller kopierat på annat sätt, ges sidan som `TEXT_INPUT` (SPEC-8.2.4). Det
    är användarens val, och skrivrutan, där inklistring är klientens (SPEC-K.4.1), ligger där
    användaren skriver brev.
14. **Falska brev**: sidan ritar var den vill i sin yta och kan rita text som ser ut som ett brev. Det
    skyddar bilaga K inte mot, och kan inte: ett märke klienten ritade i sidans yta kunde sidan härma.
    Skärmläsaren får klientens märkning, som sidan inte kan göra (SPEC-K.5.1). Beslut 34. En falsk
    *ruta* syns däremot: medan en riktig ruta har tangenterna står "förseglad ruta: sidan ser inte det
    du skriver" i klientens adressfält, där sidan inte kan rita (SPEC-11.3.13, beslut 39), också i
    helskärm med musen låst. En ruta sidan ritat själv har inget märke. Frågan om `messaging` säger
    dessutom om sidan är förseglad eller läser breven, så att användaren vet vad ett ja ger.
    En gräns: i helskärm med musen låst, när ingen ruta har tangenterna, får sidan hela fönstret
    utom raden mitt i överkanten (SPEC-11.3.9), och där kan den rita en falsk adressrad med ett
    falskt märke (granskning 0134, fynd 6). Det kräver att användaren själv har tryckt F11 och att
    sidan har fått låset efter ett tryck, och raden mitt i överkanten, som sidan inte kan rita över,
    säger då att musen är låst och att Escape släpper den. Ett riktigt märke betyder ändå alltid att
    tangenterna går till klienten: medan en riktig ruta har dem döljs klientens rader aldrig, så
    märket står i den riktiga adressraden och sidan kan inte rita över den. Ett falskt märke kan
    bara stå när ingen ruta har tangenterna, och Escape tar fram de riktiga raderna. En sida som
    lämnar sig själv medan en ruta har tangenterna ger inte nästa sida det användaren fortsätter att
    skriva: nästa sida får inga tangenter förrän användaren har tryckt i den eller tryckt Tab där
    (punkt 1). Men sidan ser pekaren och kan lämna sig själv strax före ett tryck den väntar sig, till
    exempel när användaren har läst ett äldre brev och trycker i rutan igen. Efter det trycket har
    nästa sida tangenterna, och den kan ha ritat en egen ruta på samma ställe. Märket i adressfältet
    är då borta, och det är märket som skyddar, precis som mot en falsk ruta på ett annat ställe i
    samma sida.
15. **Ett fall är sin egen värld**, som i bilaga J (SPEC-J.2.10, SPEC-K.2.15): texterna och nycklarna i
    ett fall är testdata ur fallets frö och skyddar ingenting. Frågan om en kopia har inget svar i
    ett fall, så en klient utan användare kopierar utan att fråga (granskning 0134, fynd 5); sidan
    är förseglad och kan inte läsa urklippet (SPEC-8.2.7).

Det som bilaga K inte ändrar: reläet ser det steg 1b säger, en motpart kan kopiera det den får (och en
motpart med en klient för 1.7 lämnar texten till sin sida), och ingen budbärare skyddar mot den som
sitter vid en upplåst dator.

## Test som bevisar begränsningen

Förslaget sade var de ska stå. Sedan steg 2 började byggas finns en del av dem, under de här
namnen eller som `spec_k_*`-tester; resten är kvar att skriva (`docs/brev/README.md`, Steg 2).
Varje mening i bilagan får dessutom sina `spec_k_*`-tester.

| Punkt | Test | Var | Vad det ska visa |
| --- | --- | --- | --- |
| 1 | `sealed_text_never_enters_module_memory` | `vy-cli` | efter varje frame i ett fall med tre brev och en skrivruta finns ingen byte av någon text eller av utkastet i modulens minne |
| 1, 8 | `sealed_text_stays_in_the_window_process` | `vy-shell` | inget meddelande till flikprocessen bär en byte av en text, ett utkast eller en fråga |
| 1 | `page_data_never_draws_as_a_letter_and_text_never_reaches_the_page` | `vy-id`, `vy-sealed` | art 1 ritas aldrig som ett brev, och art 0 lämnas aldrig till en förseglad sida; för steg 1 finns redan `page_data_never_draws_as_a_letter` (`modules/brev`) och `brev_wallet_the_art_of_a_letter_holds_both_ways` (`vy-id`) |
| 1 | `sealed_send_goes_only_to_the_conversations_members` | `vy-sealed` | Enter förseglar till samtalets mottagare och ingen annan |
| 2, 8 | `sealed_text_measures_at_most_four_widths_per_letter` | `vy-sealed`, `vy-shell` | det femte paret får `E_QUOTA`, också när flikprocessen frågar fönstret direkt |
| 2 | `a_letter_is_drawn_only_at_a_measured_width`, `a_letter_costs_the_page_by_its_box` | `vy-runtime`, `vy-render` | inget ritas vid ett omätt par; kostnaden är rutans och lika för två texter med samma höjd |
| 2 | `two_letters_of_the_same_height_give_the_same_display_list` | `vy-cli` | sidans lista och budget beror inte på texten |
| 1, 2 | `sealed_compose_sends_no_key_or_text_to_the_page`, `the_compose_box_redraws_without_calling_the_page` | `vy-shell`, `vy-cli` | inga tangenter utom Escape, ingen text och ingen `vy_frame` medan användaren skriver |
| 1, 8 | `text_written_after_the_page_unbinds_its_box_stays_out_of_the_page`, `spec_k_4_1_the_keys_stay_with_the_box_until_the_user_moves_the_focus`, `spec_k_4_1_a_box_the_page_stopped_drawing_keeps_the_keys`, `spec_k_4_1_the_keys_stay_with_the_box_the_page_stopped_drawing` | `vy-runtime`, `vy-sealed`, `vy-cli` (`brev_shell_tests.rs`) | en sida som slutar binda rutan eller tar bort noden får ingen text; i fönstret hamnar den i utkastet och skickas med Enter, vad flikprocessen än säger om fokus; Tab eller ett tryck utanför släpper rutan (granskning 0116, fynd 3, beslut 38) |
| 14 | `spec_k_4_1_the_keys_stay_with_the_box_the_page_stopped_drawing`, `spec_11_3_13_the_questions_say_what_the_page_sees` | `vy-cli` | märket står i adressfältet bara medan en riktig ruta har tangenterna, också i helskärm med låst mus; frågan om `messaging` säger om sidan är förseglad, och frågan om en kopia säger att andra program kan läsa urklippet (beslut 39) |
| 2 | `a_measured_height_comes_no_sooner_than_the_next_frame` | `vy-shell` | svarstiden syns bara i hela bilder |
| 2 | `typing_does_not_change_the_pages_frame_times` | `vy-shell`, `vy-cli` | samma fall med och utan `text_input` i skrivrutan ger sidan samma `dt_ms` och `now_ms` i varje frame, och fönstret visar lika många bilder |
| 2 | `a_letter_is_laid_out_once_when_it_is_measured` | `vy-sealed` | att rita en `LETTER` lägger inte ut och rastrerar inte texten på nytt |
| 2, 10 | `a_sealed_letter_is_measured_with_the_clients_font` | `vy-sealed`, `vy-runtime` | en sida vars typsnitt har en ligatur för ett ord får samma höjder för en text med och utan ordet; ett `look` utanför 0–3 och en bredd under 192 är `E_ARG` |
| 3 | `plain_open_is_refused_for_a_sealed_origin`, `a_sealed_origin_stays_sealed_after_an_update_without_sealed` | `vy-shell` | nedgraderingen nekas, och bara användaren tar bort pinnen |
| 4 | `a_sealed_page_cannot_have_clipboard`, `spec_k_2_11_copy_needs_a_press_and_never_reaches_the_page` | `vy-manifest`, `vy-runtime` | manifestet avvisas; utan oanvänt tryck `E_GESTURE`, och trycket är använt efter ett anrop |
| 4, 8 | `a_copy_without_a_gesture_leaves_the_clipboard_as_it_was`, `a_key_the_window_system_made_up_is_no_gesture_for_a_copy` | `vy-cli` (`review_0116.rs`) | fönstret prövar trycket själv: en begäran från flikprocessen utan användarens tryck inom 1 s, eller efter en tangent fönstersystemet hittade på, lämnar urklippet orört och frågar inget (granskning 0116, fynd 1) |
| 4 | `a_copy_the_user_says_no_to_leaves_the_clipboard_and_tells_the_page_nothing` | `vy-cli` (`review_0116.rs`) | klienten frågar varje gång; ett nej lämnar urklippet orört, trycket är använt, och sidan får inget veta efter nej eller ja (beslut 37) |
| 4, 13 | `a_copied_letter_does_not_reach_the_page_by_a_paste`, `other_text_is_pasted_into_the_page_as_ever` | `vy-cli` (`review_0116.rs`) | Ctrl+V med ett brev klienten kopierat ger inte sidan texten, också med `\r\n`; en annan text klistras in som förut (fynd 2) |
| 4, 13 | `a_copied_letter_does_not_reach_the_page_from_the_input_method`, `a_page_of_another_site_gets_no_copied_letter` | `vy-cli` (`review_0134.rs`) | text som inmatningsmetoden lämnar prövas som en inklistring; en annan sajts sida med `clipboard` läser ett tomt urklipp efter ett ja och får brevet varken med Ctrl+V eller ur inmatningsmetoden, men annan text som förut (granskning 0134, fynd 2 och 3, beslut 40) |
| 4 | `spec_k_2_11_the_page_learns_no_text_only_that_it_was_asked_and_the_answer` | `vy-cli` (`review_0134.rs`) | av frågan själv får sidan bara beskedet att låset släpptes; ber den om låset medan frågan står får den `a = 0`, `b = 3`, och efter frågan låset; efter ett ja ger Ctrl+V `KEY_UP` för V och ingen text, efter ett nej texten i urklippet (granskning 0134, fynd 1, och 0135, fynd 1) |
| 1, 8 | `spec_k_4_1_a_box_bound_anew_to_the_node_with_focus_takes_the_keys` | `vy-sealed`, `vy-runtime` | binder sidan noden med fokus till ett annat samtals ruta eller sökrutan får den rutan tangenterna, en ruta har dem hela tiden, och sidan får ingen tangent och ingen text (granskning 0134, fynd 5) |
| 1, 8 | `a_press_in_the_clients_box_is_no_press_for_the_page`, `spec_k_4_1_the_pointer_in_the_box_is_the_clients` | `vy-cli` (`brev_shell_tests.rs`), `vy-shell` | ett tryck inom rutan når inte sidan och räknas inte som sidans tryck: en begäran om en kopia efter det ger ingen fråga, och släppet öppner ingen adress utanför Vy; efter ett tryck utanför rutan kommer frågan; rörelser och släpp inom rutan är också klientens (granskning 0134, fynd 6, och 0140, fynd 1) |
| 1, 14 | `spec_k_4_1_the_next_page_gets_no_keys_until_the_user_presses_or_tabs`, `spec_k_4_1_the_pointer_in_the_box_is_the_clients` | `vy-cli` (`brev_shell_tests.rs`), `vy-shell` | rutan och märket går redan medan nästa sida laddas; lämnas sidan medan rutan har tangenterna får nästa sida varken tangenter, text eller inklistring, inte heller efter en rörelse eller ett scroll; efter Tab eller ett tryck får den text, också efter ett tryck i en egen ruta som redan har tangenterna (granskning 0135, fynd 4, och 0140, fynd 1 och 2) |
| 4, 13 | `spec_11_3_13_a_copied_letter_held_back_is_said_in_the_clients_row`, `one_character_is_what_the_user_sees_as_one` | `vy-cli` (`review_0135.rs`), `vy-shell` | adressfältet säger i fyra sekunder, i den flik där det hände, att ett kopierat brev inte klistras in, efter Ctrl+V och efter text ur inmatningsmetoden, och inget efter annan text; det användaren ser som ett tecken prövas inte, men taggar efter en bokstav, rader av variantväljare och ZWJ mellan annat än bilder gör det (granskning 0135, fynd 3, och 0140, fynd 3 och 5) |
| 15 | `spec_k_2_15_a_run_without_a_user_copies_without_asking` | `vy-cli` (`review_0134.rs`) | utan användare lägger `msg_copy` på ett tryck brevets text i körningens urklipp utan fråga, och utan tryck `E_GESTURE` |
| 5 | `spec_k_2_10_forward_asks_in_the_clients_row_every_time`, `a_forward_a_tab_process_forges_without_a_press_asks_nothing` | `vy-cli` (`brev_shell_tests.rs`) | utan oanvänt tryck `E_GESTURE` och ingen fråga, också för en begäran som flikprocessen förfalskar; efter ett tryck frågar klienten i sin rad med sajten och båda kontona med ID-tjänst, varje gång; ett nej är `E_DENIED`, och efter tre nej frågar den inte mer; ett ja förseglar brevet som art 2 med det första kontot, medan sidan får ett handtag och ingen text |
| 1, 5 | `spec_k_2_16_a_forward_names_whom_it_was_first_from`, `brev_wallet_the_art_of_a_letter_holds_both_ways` | `vy-sealed`, `vy-id` | en vidarebefordran visas med raden om det första kontot, behåller det vidarebefordrad igen, och en sida som läser breven får den som text med samma rad |
| 1, 5 | `the_art_comes_first_and_is_one_of_two`, `the_art_of_a_letter_goes_through_and_a_strange_one_opens_nowhere`, `a_forwards_first_account_is_a_name_as_a_certificate_has`, `a_forward_forwarded_again_names_who_sent_it` | `vy-brev`, `vy-id`, `vy-cli` | ett första konto som inte är ett namn och en värd som i ett certifikat öppnas inte och ändrar ingenting; frågan före en ny vidarebefordran nämner också den som skickade brevet (granskning 0142, fynd B) |
| 1, 4 | `spec_k_4_3_a_selection_is_copied_by_the_client`, `spec_k_4_3_the_user_selects_in_a_letter`, `a_letter_selection_tells_the_page_nothing_and_the_latest_wins` | `vy-cli` (`brev_shell_tests.rs`), `vy-sealed` | användaren markerar bara i ett brev med flaggan och en alfa på minst 128, och bara där sidans klipp låter det synas, tryck och drag; flyttar sidan brevet ur klippet under draget tar markeringen slut utan att fönstret fallerar (fynd A); ett C som sidan sett gå ned ser den gå upp (fynd C); klienten ritar markeringen över en yta sidan lagt över brevet, och raden säger att den kopierades; sidan får varken trycket eller släppet av C, också när markeringen inte rymmer någon text; Ctrl+X är sidans, och Ctrl+C kopierar den markering som gjordes sist |
| 6 | `search_results_are_drawn_never_returned` | `vy-sealed`, `vy-cli` | bara `MSG_SHOW` för den träff användaren går till |
| 7 | `the_exposed_tree_has_the_text_and_the_pages_tree_does_not` | `vy-shell`, `vy-cli` | SPEC-K.5.1 |
| 9 | `a_long_letter_is_laid_out_within_its_cap`, `direction_marks_stay_in_the_box` | `vy-sealed` | 32 KiB text läggs ut inom taket; riktningstecken ritar inte utanför rutan |
| 12 | `spec_9_5_7_sealed_text_is_never_on_disk` | `vy-cli` (`brev_shell_tests.rs`) | en annan flik med samma sida och nästa sida i fliken ritar inte brevet, också när flikprocessen lägger dess handtag i listan; ingen fil i klientens egen mapp, där den håller identiteten som ett fönster gör, ingen logg i devtools och inget av det sidan fått, som är det en inspelning håller, har ett brevs text eller ett utkast; en förseglad origin står i filen med svaren och glöms inte vid utloggning |
| 1, 15 | `handles_are_numbered_in_order_and_die_with_the_instance` | `vy-runtime` | handtagen är deterministiska och gäller bara sin instans |
| 1, 7, 15 | `brev2-800x600@1-samtal`, `brev2-800x600@1-skriv` | `conformance/` | guldbilder med förseglad text och skrivruta, och det träd klienten lämnar |
