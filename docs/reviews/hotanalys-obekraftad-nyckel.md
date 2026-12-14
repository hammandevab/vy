# Hotanalys: en obekräftad utgivare får fråga om sin egen server (SPEC-7.4.7)

Skriven av byggagenten den 6 december 2026, före granskning. Regeln är ingen ABI-import och
kräver ingen hotanalys enligt CLAUDE.md, men den ändrar när klienten ger en sida rättigheter, och
det är det begränsade läget som skyddar användaren mot sidor den inte kan lita på. Normativ text:
`SPEC.md` SPEC-7.4.3 och SPEC-7.4.7. Testerna som nämns sist finns och är gröna.

## Vad

**Bakgrund.** Vid första besöket litar klienten på utgivarens nyckel bara när den står både i
originens `/.well-known/vy-key` och i en TXT-post vid `_vy.<värd>` (SPEC-7.4.5). Annars körs
sidan i begränsat läge, och ingen capability beviljas (SPEC-7.4.3). Under ett delat värdnamn, som
Railways `up.railway.app`, kan utgivaren inte lägga någon TXT-post. Arena, som behöver nå sin
server, går därför inte att spela från den publika adressen. Ägaren valde den 6 december att
behålla adressen och ändra regeln.

**Regeln (SPEC-7.4.7).** En sida får fråga om `net`, och om inget annat, när allt detta gäller:

- det är ett första besök: origin har ingen pinnad nyckel;
- det enda som saknas är DNS-posten: `_vy.<värd>` har ingen `v=vy1`-post alls. En post som anger
  en annan nyckel eller en post som inte går att läsa räcker inte (ett uppslag som misslyckas ger
  sedan den 14 december 2026 en fråga om `net` och inget annat, SPEC-7.4.8, se sist);
- manifestet verifieras med den nyckel det anger, och nyckeln står i originens
  `/.well-known/vy-key`, och i nyckelloggen om origin serverar en (SPEC-7.6.2);
- varje origin i sidans `net`-begäran är sidans egen `https://`-origin, med samma värd och port.

Då frågar klienten: "Utgivaren av <värd> är inte bekräftad. Får sidor därifrån skicka och ta emot
data från sin server?" (kortare i ett smalt fönster). `net` beviljas först efter Tillåt. Svaret sparas för origin och nyckel tillsammans: en annan nyckel vid
samma origin frågas på nytt. Det användaren har beslutat för originens betrodda sidor gäller inte
här, och tvärtom. Ingen nyckel pinnas och ingen logg sparas: nästa besök bedöms på nytt, och den
dag DNS-posten finns litar klienten på sidan som vanligt. Sidan är kvar i begränsat läge i allt
annat. Adressfältet visar "begränsat läge" och skälet, och en knapp för `net` som tar tillbaka
svaret.

**En brist som rättas samtidigt (SPEC-7.4.3).** Under arbetet fann jag att ett klick på en
grå capability-knapp i adressfältet beviljade den, också i begränsat läge och vad skälet än var:
osignerade sidor, sidor med förfalskad signatur, sidor vars nyckel DNS säger emot, lokala filer.
Beslutet sparades dessutom som "tillåt" för origin. Så har klienten gjort sedan M4, också i
v0.4.0. Ingen sida kan klicka åt användaren, så det krävde användarens eget klick, men det bröt
mot SPEC-7.4.3. Nu beviljar en knapp bara det som får beviljas: allt för en betrodd sida, `net`
enligt SPEC-7.4.7, och ingenting annars. SPEC-7.4.3 säger det nu uttryckligen.

**Vad det betyder för v0.4.0, nu när rummen ligger på den publika servern.** I v0.4.0 kan Arena
spelas därifrån med ett klick på den grå knappen `net`, genom bristen och inte genom regeln. För
Arena är det ofarligt: nätet når bara Arenas egen server. Men samma klick ger i v0.4.0 vilken sida
som helst vilken rättighet som helst, och sparar ett "tillåt" för dess origin. Det gäller tills en
klient med rättningen är släppt (0.4.1); att släppa den är ägarens beslut. Arenas ruta säger inte
åt någon att klicka på en viss knapp, eftersom sidan inte kan veta vilken Vy den körs i.

**De "tillåt" som bristen har skrivit** ligger kvar i användarens fil med beslut (`grants.txt`).
Den nya klienten släpper inte fram dem för en sida i begränsat läge, men den dag en sådan origin
blir betrodd gäller de. Klienten kan inte skilja dem från användarens egna beslut för en betrodd
sida, och tar därför inte bort dem.

## Vem kan missbruka

1. **Den som serverar sidor på ett värdnamn utan DNS-post.** Det är precis de sidor regeln gäller:
   vem som helst med en tjänst på Railway, GitHub Pages och liknande. Ingen av dem har bevisat
   vem de är. Med ett ja kan en sådan sida skicka allt som görs i den till sin egen server:
   tangenttryckningar, pekarens rörelser, det man skriver.
2. **En sida som lurar fram ett ja**, med en bild som säger att något går sönder annars, eller
   genom att se ut som en tjänst man litar på (nätfiske).
3. **Den som tar över en server efter ett ja.** Vid samma origin och nyckel gäller ja:et.
4. **Den som tar över en server vars ägare har lagt en DNS-post**, och vill ha fram frågan där
   klienten annars bara hade visat begränsat läge.
5. **Den som kan förfalska DNS-svar till användaren**, så att en post som finns ser ut att saknas.
6. **En sida som begär mer än sin egen server**: andra origins, lagring, urklippet.
7. **En övertagen flikprocess**, som vill bevilja sig `net` själv, eller nå något annat än
   sidans origin.
8. **En användare som klickar Tillåt utan att läsa**, för att frågan kommer ofta.

## Hur begränsas det

1. **Användaren bestämmer, och vet vad den bestämmer.** Inget beviljas utan ett ja, och frågan
   säger att utgivaren inte är bekräftad. Adressfältet visar hela tiden "begränsat läge" och
   skälet ("nyckeln saknas i DNS"). Svaret tas tillbaka med ett klick på `net`. Vad en sida kan
   skicka är vad användaren gör i den, och bara till servern som redan har serverat sidan och
   alltså redan vet att användaren är där.
2. **Bara den egna servern.** En sida som begär någon annan origin får ingen fråga alls. Allt
   annat än `net` är nekat och kan inte beviljas, varken genom en fråga eller en knapp, och inte
   av något som står i filen med användarens beslut (klienten släpper bara fram det som får
   beviljas). Lagring finns inte, så en sida kan inte känna igen användaren vid nästa besök
   genom klienten. Adressklasserna gäller som för alla sidor (SPEC-9.5.3): en sida från nätet
   når inte användarens egen dator eller hemmanät.
3. **Svaret gäller en nyckel.** En ny nyckel vid samma origin, som efter ett övertagande av
   servern, frågas på nytt. Svaret sparas under hela nyckeln, inte dess id på 64 bitar. Den som
   vill behålla ja:et behöver utgivarens privata nyckel, och den som har den kan redan signera
   vad som helst.
4. **Bara när DNS inte säger något.** En post som anger en annan nyckel betyder att originens
   ägare har sagt vilken nyckel som gäller, och att sidan inte är signerad med den. Då finns ingen
   fråga, som förut. Detsamma gäller en post som ska vara en `v=vy1`-post men inte går att läsa
   (versaler, citattecken kvar, inget mellanslag): ägaren har sagt något, och det tas inte för
   tystnad (skälet "DNS-posten går inte att läsa"). Ett uppslag som misslyckas gav först heller ingen
   fråga, eftersom klienten då inte vet vad ägaren har sagt; sedan den 14 december 2026 ger det
   frågan om `net` och inget annat (SPEC-7.4.8, se sist). En origin med pinnad nyckel omfattas aldrig;
   en okänd nyckel där är okänd och inget annat (SPEC-7.4.4). När något annat än DNS också håller
   sidan utanför (en förfalskad signatur, en nyckel servern inte publicerar, en logg som inte
   listar den eller inte går att läsa) visas det skälet och ingen fråga.
5. **Den som kan förfalska DNS-svar kan redan mer.** Med ett förfalskat svar som anger sin egen
   nyckel får den full tillit och en pinnad nyckel i dag. Att förfalska ett svar utan post ger med
   den nya regeln mindre: en fråga, och bara om sin egen server.
6. **Begäran prövas som förut** (punkt 2).
7. **Huvudprocessen bestämmer.** Frågan, svaret och vilka capabilities fliken har hålls i
   huvudprocessen, och varje anrop från sidan prövas där mot det beviljade och mot manifestets
   origins (SPEC-9.1.3, SPEC-5.2.8). Flikprocessen kan inte bevilja sig något. Svaret sparas under
   hela nyckeln ur originens nyckelfil, den som signaturen verifierades med, inte under en sträng
   ur manifestet.
8. **En fråga per origin och nyckel, en gång.** Svaret sparas, så frågan kommer inte tillbaka för
   samma sajt och nyckel. Frågan nämner värden där fönstret har plats, och säger vad ett ja ger:
   att sidor därifrån får skicka och ta emot data från sin server. I ett smalt fönster blir den
   kortare och säger fortfarande att utgivaren inte är bekräftad; bara i det allra smalaste
   kortas den sista formuleringen. Knappen "Tillåt" går inte att träffa förrän frågan har stått
   ett ögonblick (`DIALOG_ARM_MS`, som för alla frågor), så att en sida inte kan lägga den under
   ett klick.

## Det som inte begränsas

- **Nätfiske.** En sida som ser ut som en bank och får ett ja kan skicka det man skriver till sin
  server. Klientens försvar är frågan och raden om begränsat läge, inte mer. Det är samma läge
  som på webben, med en fråga till.
- **Att användaren tröttnar.** Fler sidor under delade värdnamn betyder fler frågor.
- **Vem utgivaren är.** Regeln säger ingenting om det, och det är därför sidan är kvar i
  begränsat läge.
- **Äldre klienter** (v0.4.0) frågar inte, och bristen med knapparna finns kvar i dem tills en ny
  version släpps (ovan).
- **Ett svar gäller sajtens nyckel.** Byts nyckeln, frågas användaren igen. Den publika servern
  behåller sin nyckel mellan byggen bara om `VY_KEY` är satt hos Railway
  (`docs/notes/prep-release-deploy.md`); annars kommer frågan efter varje bygge.

## Test som bevisar begränsningen

| Hot | Test |
| --- | --- |
| 1, 6 frågan bara om `net` till den egna servern, allt annat nekat; origins som bara liknar den egna | `spec_7_4_7_a_page_dns_says_nothing_about_may_ask_for_its_own_server` (vy-proto) |
| 4, 5 en post med annan nyckel, en post som inte går att läsa, en pinnad origin, en nyckel servern inte publicerar, en förfalskad signatur, en logg utan nyckeln, en logg som inte går att läsa; och skälet som visas | `spec_7_4_7_nothing_else_lets_a_restricted_page_ask` (vy-proto) |
| 3, 4 ingenting sparas: ingen pinne, inget logghuvud, ingen efterträdare | `spec_7_4_7_nothing_is_kept_for_an_unconfirmed_origin` (vy-proto, efter granskarens prov) |
| 1, 7 hela vägen: hämtningen, frågan, ett nekat anrop före ja, ett anrop till servern efter, och ett nekat till en annan origin | `spec_7_4_7_from_the_fetch_to_a_request` (vy-shell) |
| 1, 3 frågan, ja och nej, svaret sparat för origin och nyckel, en annan nyckel frågas på nytt, knappen tar tillbaka, inget annat kan beviljas | `spec_7_4_7_the_user_is_asked_and_the_answer_is_kept_for_origin_and_key` (vy-shell) |
| 2 en knapp i begränsat läge beviljar ingenting, och inget sparas för origin | `spec_7_4_3_a_badge_grants_nothing_in_restricted_mode` (vy-shell) |
| 8 frågan med värden, och kortare men hel i smalare fönster | `spec_9_6_1_chrome_layout_is_deterministic` (vy-shell, `chrome.rs`) |
| 7 huvudprocessen prövar varje anrop | `spec_5_2_8_main_process_gates_page_requests`, `spec_9_5_3_page_requests_reach_by_the_page_class` (vy-shell, som förut) |

Planterade fel som testerna fångar: ett skäl till frågan utöver en saknad post, en fråga utan
kontroll av loggen, en logg som inte går att läsa tagen för ingen logg, en knapp utan kontroll,
svaret sparat för origin i stället för origin och nyckel, och nyckeln tappad mellan hämtningen och
fönstret. Granskaren planterade femton fel i hämtningen och policyn (granskning 0048); de tre som
då gick igenom fångas nu av testerna ovan.

## Ändring den 14 december 2026: ett uppslag som misslyckas frågar om `net` (SPEC-7.4.8)

**Vad.** Ägaren provade Arena på en ny dator där uppslaget av Railways värd misslyckades (skälet
"DNS-uppslaget misslyckades"): ingen fråga kom, `net` gick inte att bevilja, och spelet gick inte
att spela. På den gamla datorn svarade uppslaget "ingen post", och frågan kom. Nu ger ett
misslyckat uppslag vid första besöket frågan om `net` för sidans egen `https://`-origin, och
inget annat: inte `identity`, som en saknad post ger (SPEC-G.2.7 följer SPEC-7.4.7, och den nya
regeln står i en egen mening, SPEC-7.4.8, så att den frysta bilagan betyder det den betydde).
Klienten skriver hela skälet i sin logg (`vy-shell: <adress> in restricted mode: ...`).

**Vem kan missbruka.** Den som har tagit över en sajts webbserver, för användare vars uppslag
misslyckas. Det är inte samma sak som att förfalska ett svar utan post (punkt 5): med en namnserver
som prövar DNSSEC blir ett förfalskat svar SERVFAIL, och DNS över TLS eller HTTPS går att blockera
men inte förfalska. Och uppslaget misslyckas ofta av sig självt, som på ägarens dator. För en sajt
som har lagt sin DNS-post skyddar posten alltså nu bara de användare vars uppslag fungerar: de andra
får frågan, med "utgivaren är inte bekräftad", om sidan får nå sin egen server (granskning 0091,
fynd 2). Ägaren valde det den 14 december för att Arena ska gå att spela på fler datorer, och kan
ändra sig när loggen har visat vilket fel hans dator får: är det Windows sätt att säga "ingen post"
hör rättningen hemma i `dns.rs`.

**Hur begränsas det.** Som för en saknad post: bara vid första besöket, bara när manifestet
verifieras med nyckeln i `/.well-known/vy-key` (och i loggen om origin har en), bara om `net` och
bara för sidans egen `https://`-origin, och svaret gäller origin och hela nyckeln. Ingen nyckel
pinnas, och en origin med pinnad nyckel berörs inte. `identity` och allt annat nekas. En post som
anger en annan nyckel eller inte går att läsa ger fortfarande ingen fråga.

**Test som bevisar begränsningen.** `spec_7_4_8_a_failed_lookup_asks_about_net_alone` (vy-proto):
fyra sorters misslyckanden ger skälet `DnsFailed`, frågan om `net` och inget annat;
`review_0091_a_failed_lookup_asks_about_net_and_not_who_the_user_is` (vy-proto): en sida som
Arena får frågan om `identity` efter en saknad post men inte efter ett misslyckat uppslag;
`review_0091_each_failure_asks_under_the_whole_key_and_a_later_record_ends_it` (vy-proto): varje
sorts fel frågar under hela nyckeln, och en post som senare anger en annan nyckel ger ingen fråga.
