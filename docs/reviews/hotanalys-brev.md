# Hotanalys – brev (`msg_device`, `msg_seal`, `msg_open`, `MSG_DONE`, capabilityn `messaging`, förslag till ABI 1.7)

Skriven av den som föreslår importerna, före koden i klienten, som CLAUDE.md kräver för en ny
ABI-import. Ägaren bad den 16 december 2026 om en budbärare som Signal, "helt enligt specen" men på
Vys egen teknik, med den säkra varianten: ett dumt relä, nycklar bara i klientens plånbok, förseglad
text i ett andra steg, ingenting i vila, kod som går att kontrollera och Vy-ID i stället för
telefonnummer. Bakgrunden och kravkartan står i `docs/brev/README.md`, den föreslagna bilagan i
`docs/brev/bilaga-J-forslag.md`.

Läget (efter granskning 0113): steg 1 och 1b ligger på main. Bilagan står i `SPEC.md` som
bilaga J, ABI 1.7 under arbete, med plånboken (`vy_id::brev`), reläet i `vy-serve`, värdsidan i
`vy-runtime`, frågorna i fönstret och sidan `modules/brev`. Granskning 0109 hittade fyra hot som
den här sidan saknade eller sade motsatsen om (en ny enhet syntes inte, främlingar kunde trycka ut
samtal, reläet räknade inte `send` och hade inget gemensamt tak, och sidan tålde inte ett relä som
inte väntar). De är rättade och står nedan, i punkt 2, 6 och 9. **Protokollkoden har inte granskats
av någon kryptograf och ska granskas av en utanför projektet före en publik lansering.** Ägaren
ändrade beslut 4, 19 och 20 den 16 december 2026 för sitt prov: Brev ligger på main, och den
publika servern har reläet påslaget (`VY_BREV_RELAY=1` i bilden; av som standard i `vy-serve`).
Inget riktigt meddelande ska gå genom Brev före granskningen. Där den här sidan
säger att något begränsas av kryptografin gäller det under den förutsättningen.

Steg 1b (dold avsändare, beslut 8) är byggt på samma gren: varje kuvert är förseglat till
mottagarenhetens identitetsnyckel med avsändarens certifikat inuti, och reläet ser inte längre vem
som skickar. Punkt 5, 9 och 13 och avsnittet "När reläet inte vet avsändaren" sist under *Hur
begränsas det* säger vad det ändrar.

Steg 2 (förseglad text) är inte en del av förslaget till 1.7, men hoten mot det står här, under
egna nummer, eftersom ägaren valde det som målet och 1.7 måste lämna vägen dit öppen.

## Vad

Tre importer, nummer 49–51, en händelse, nummer 22, och en capability, nummer 8 (numren gäller om
ABI 1.6 inte får fler innan den fryses).

- `msg_device(ptr, len)`: sidan lämnar en fråga från sitt relä och får enhetens publicering
  (åtgärd 1) eller enhetens bevis (åtgärd 2) tillbaka i `MSG_DONE`. Publiceringen är publik:
  kontots Vy-ID-certifikat, enhetens certifikat (kontots nyckel går i god för enhetens två
  nycklar), en signerad förnyckel och engångsnycklar, allt signerat av enheten över sajtens origin
  och frågan. Beviset är enhetens id och en signatur över origin och frågan, så att reläet lämnar
  ut kön bara till enheten.
- `msg_seal(ptr, len)`: sidan lämnar en mottagare (ett nyckelpaket från reläet eller en sessions
  id) och en text, och får ett kuvert. Plånboken prövar paketet, pinnar motpartens kontonyckel och
  frågar användaren innan den skriver till ett nytt konto eller till en ny nyckel.
- `msg_open(ptr, len)`: sidan lämnar ett kuvert och får avsändaren (som plånboken prövat) och
  texten, eller `E_ARG` utan skäl.
- `messaging` begärs i manifestet (`"abi": "1.7"`). Den beviljas aldrig när sidan laddas och aldrig
  i begränsat läge utom för en sida som SPEC-7.4.7 gäller (beslut 36); klienten frågar användaren
  första gången sidan anropar `msg_device`.

Sidan får aldrig en nyckel som öppnar något. Reläet, `/_vy/brev/` i `vy-serve`, lagrar publika
nyckelpaket och kuvert per mottagarenhet med en tid att leva, och har ingen nyckel som öppnar ett
brev. Sedan steg 1b säger ett kuvert reläet bara vilken enhet det ska till och hur långt det är. Kuvertets format, X3DH och Double Ratchet står i `crates/vy-brev`, delade av plånboken (som
förseglar och öppnar) och reläet (som bara läser formen och prövar signaturer).

## Vem kan missbruka

1. **Brev-sidan själv i en buggig eller elak version**, eller en annan sida på samma origin, som
   vill läsa användarens brev eller skicka dem vidare till sin egen server.
2. **En sida som vill få ut nycklarna**: enhetens nycklar, sessionernas kedjor eller Vy-ID-nyckeln.
3. **En annan sajt** som vill använda användarens Brev-enhet, sessioner eller nycklar, eller
   skicka brev som ser ut att komma från användarens enhet hos Brev.
4. **En sida som skriver i användarens namn utan att användaren vill**: skräppost, trakasserier
   eller ett meddelande till ett konto som användaren aldrig valt.
5. **Reläet**, eller den som bryter sig in i det: vill läsa, ändra, byta, spela upp igen, sortera
   om eller kasta kuvert, eller ge ut en egen nyckel i en annans namn.
6. **ID-tjänsten**: utfärdar ett certifikat för Bos konto med en nyckel som den själv har, och
   står mellan Ada och Bo.
7. **Den som avlyssnar nätet**.
8. **En elak motpart**: skickar kuvert med fel form, enorma luckor i numreringen, nycklar av låg
   ordning, eller samma kuvert igen.
9. **Den som vill tömma resurser**: fyller en enhets kö, tömmer en enhets engångsnycklar, eller
   låter plånboken räkna X3DH på skräp.
10. **En flikprocess som tagits över** (sandlådan har ett hål) och vill försegla eller öppna åt en
    annan origin, eller få nycklarna.
11. **Den som får tag i datorn**: en stulen eller lånad dator, upplåst eller avstängd.
12. **Den som tagit över sajtens webbserver men inte dess domän**, eller som har utgivarens nyckel,
    och lämnar ut en elak version av sidan, kanske till en enda användare.
13. **Den som vet vem som skriver till vem**: metadata hos reläet (vem, när, hur mycket, från vilken
    adress).
14. **En kvantdator i framtiden**, och den som sparar kuvert i dag för att öppna dem då.
15. **Sidan i steg 2**, när den inte längre får texten: vill ändå räkna ut den genom att mäta,
    söka, vidarebefordra, ta tid eller be om klartextformen.
16. **Den som kör sviten**: ett konformansfall har nycklar och identiteter i klartext.

## Hur begränsas det

1. **Steg 1 begränsar det inte, och säger det.** I steg 1 får sidan texten (`msg_open`) och lämnar
   den (`msg_seal`), och den har `net` mot sin egen origin, där reläet ligger. En elak version av
   sidan kan alltså läsa och skicka vidare varje brev som kommer medan den körs. Det är samma läge
   som i Signal, där appen har både text och nycklar: skyddet är att koden som körs är koden som
   granskats. I Vy är det fyra saker som redan finns (punkt 12): signerade paket (SPEC-7.4.1), en
   utgivarnyckel som pinnas vid första besöket och bara byts genom rotation (SPEC-7.4.4), en
   transparenslogg för nycklarna (SPEC-7.6) och reproducerbara byggen (SPEC-9.7.1). Det som är
   bättre än Signal redan i steg 1: sidan kan aldrig få en nyckel (punkt 2), så en elak version kan
   bara läsa det som kommer medan den körs, inte det som kom före eller kommer efter, och inte från
   en annan dator. Ingenting sparas på disk (sidan har ingen `storage`). Steg 2 tar bort hotet: se
   punkt 15.
2. **Nycklarna lämnar aldrig plånboken** (SPEC-J.2.7, som SPEC-G.2.5). Enhetens nycklar, förnycklar
   och sessioner finns i plånbokens tråd i den process som har fönstret. Ingen import ger ut en
   nyckel: det som går till sidan är publika nycklar, signaturer, kuvert och, i steg 1, text.
   Vy-ID-nyckeln signerar en sak för Brev, enhetens certifikat, under etiketten `brev device 1`,
   som inte är början på någon etikett Vy-ID signerar med (`vy-id ...`); `id_sign` kan inte få
   den att signera ett enhetscertifikat, och `msg_device` kan inte få den att signera ett intyg.
   Ingen nyckel som öppnar ett brev görs ur Vy-ID-nyckeln, eftersom den kan hämtas från
   ID-tjänsten med lösenordet: den som gissar lösenordet kan göra en ny enhet, men öppnar inget som
   skickats till den gamla. Kontakterna ser den nya enheten som ett nyckelbyte (punkt 6):
   plånboken pinnar kontots enhet och inte bara dess nyckel, ett brev från en annan enhet öppnas
   med läget 2, som sidan visar som "ny enhet, bekräfta", och inget förseglas till den förrän
   användaren har sagt ja i klientens rad (granskning 0109, fynd 1). Reläet raderar inte den gamla
   enhetens kö när en ny registreras: den gamla får det som väntade och sedan 410, och den som
   skriver till den gamla får 410 och hämtar det nya paketet, som plånboken frågar om.
3. **Allt är per origin och konto** (SPEC-J.2.1, SPEC-J.2.7). Plånboken gör en enhet för varje
   origin och konto, signerar publiceringar och bevis över den origin den själv hämtade sidan från,
   och använder aldrig en origins sessioner för en annan. Ett bevis eller en publicering gjord för
   en origin gäller inte hos en annan (testet `a_proof_holds_only_for_its_device_relay_and_challenge`
   och `a_publication_holds_only_for_its_relay_and_challenge`). En annan sajt får en egen enhet, och
   bara om användaren säger ja till den.
4. **Ett nytt konto kräver ett ja i klientens rad** (SPEC-J.2.3). Plånboken förseglar till ett konto
   den inte har brevväxlat med för origin, eller vars nyckel har bytts, först när användaren har sagt
   ja i klientens egen rad, efter ett tryck i sidan, med kontots namn och ID-tjänst utskrivna. En
   sida kan alltså inte börja skriva till ett nytt konto i användarens namn. Till ett konto
   användaren redan skriver med kan en elak sida skicka vad den vill i steg 1, högst 600 begäranden i
   minuten (SPEC-J.2.6); det är samma sak som att den kan läsa (punkt 1). Steg 2 flyttar även
   skrivandet till klientens del. Ett konto användaren inte har skrivit till hamnar som en förfrågan
   (läge 1 i `msg_open`) från sitt första brev, av vilken art som helst, och förblir det tills
   användaren skriver; ett första brev med sidans data gör inte texten efter det känd (granskning
   0111, fynd 1, `spec_j_2_4_an_account_is_a_request_until_the_user_writes_to_it`). Sidan skickar
   inga kvitton förrän användaren svarat (CNT-002).
5. **Reläet ser inget och kan inte ändra något utan att det märks.** Kuverten är förseglade med
   ChaCha20-Poly1305 under nycklar som bara de två enheterna har; hela huvudet och sessionens
   associerade data är autentiserade, så en ändrad byte var som helst gör att kuvertet inte öppnas
   (`a_tampered_byte_is_rejected`, `property_random_and_mangled_envelopes_never_open`). Samma kuvert
   en gång till öppnas inte (`a_replay_is_rejected`); ett första brev vars basnyckel enheten redan
   tagit avvisas, och en engångsnyckel används en gång (`a_one_time_prekey_is_used_once`). Kuvert i
   fel ordning öppnas (`out_of_order_delivery`). Ett kastat kuvert kan reläet inte dölja för alltid:
   kedjans nummer visar luckan (Double Ratchet), och leveranskvitton (steg 1) är krypterade. Reläet
   kan ge ut en egen nyckel i Bos namn bara om det också kan visa ett enhetscertifikat signerat med
   Bos kontonyckel och ett Vy-ID-certifikat från en tjänst plånboken litar på; annars faller
   `Device::initiate` på signaturen. Det kan byta en engångsnyckel, som inte är signerad i X3DH; då
   öppnas inte det första brevet, och inget annat händer (testet i
   `a_publication_holds_only_for_its_relay_and_challenge`). Sedan steg 1b är också kuvertets yttre
   lager autentiserat: huvudet är det förseglade innehållets associerade data, och avsändarens tagg
   täcker huvudet och hela innehållet. Reläet kan inte byta avsändarens certifikat, flytta ett inre
   brev till ett annat kuvert eller sätta ihop två kuvert (`the_sender_is_proven_by_its_certificate_and_its_tag`,
   `property_random_and_mangled_envelopes_never_open`).
6. **ID-tjänsten är den svaga punkten, som telefonnumret är Signals.** En tjänst som ljuger om vems
   en nyckel är kan stå mellan två användare som aldrig brevväxlat förut. Efter första brevet pinnar
   plånboken kontots nyckel och enhet, och ett byte av någon av dem visas (läge 2 i `msg_open`) och
   kräver ett nytt ja innan något skickas till den nya (SPEC-J.2.3, granskning 0109 fynd 1). Mot en tjänst som ljuger redan
   första gången hjälper bara att jämföra säkerhetsnummer utanför Brev (CNT-005, steg 4) eller en
   offentlig logg över kontonycklar (nyckeltransparens, ägarbeslut). I steg 1–3 litar plånboken bara
   på sin egen ID-tjänst för andras certifikat (SPEC-9.5.6, ägarbeslut 10). Ett certifikat vars tid
   har gått ut godtas bara för en kontonyckel som plånboken redan har pinnat, och en nyckel pinnas
   bara med ett certifikat i sin tid (beslut 17): en gammal nyckel som läckt, med ett utgånget
   certifikat, kan inte börja en ny kontakt, och inte heller en ny enhet för en känd. Reläet
   registrerar en enhet bara med ett certifikat i sin tid eller ett som gick ut för högst ett dygn
   sedan (granskning 0109, fynd 7). Ett första brev med ett utgånget certifikat ger
   `E_NET`, ingenting i plånboken ändras, och kuvertet ligger kvar i kön tills avsändaren har
   förnyat (SPEC-J.2.4).
7. **Nätet ser kuvert i HTTPS** (SPEC-7.1.3). Den som avlyssnar ser samma sak som reläet (punkt 13).
8. **En elak motpart når inte längre än kryptografin och gränserna tillåter.** Ett kuvert har en
   version, en form och en längd som prövas innan något räknas (`the_envelope_is_versioned_and_length_checked`);
   en lucka över 1 000 nycklar i en kedja avvisas och lämnar sessionen orörd, och sessionen sparar
   högst 1 000 överhoppade nycklar, de äldsta går först (`skipped_message_keys_are_capped`). En
   publik nyckel av låg ordning, som ger en delad hemlighet av nollor, avvisas
   (`a_key_of_low_order_is_refused`). Ett kuvert som inte öppnas ändrar ingenting i sessionen. Det
   en motpart får läsa kan den kopiera, som i varje budbärare.
9. **Resurser har tak** (granskning 0109, fynd 2, 3 och 4). Reläet tar emot kuvert bara av rätt
   form (`vy_brev::peek`), med en tid att leva. Det räknar `nonce`, `keys` och `send` per adress,
   en IPv6-adress per /64 som `/_vy/id/` gör: 120 frågor och paket och 60 kuvert i minuten. En
   adress får ha högst 50 kuvert som väntar i en kö och 1 000 i alla, en kö högst 1 000 och 32 MiB,
   och alla köer tillsammans högst 50 000 kuvert, ungefär 200 MB på volymen där ID-tjänstens konton
   ligger. En främling kan alltså inte fylla någons kö från en adress, och inte volymen från ett
   fåtal. Sedan granskning 0113 (fynd 2 och 3) tar varje kö fem kuvert till när de 50 000 är fulla,
   och varje adress får ha fem sådana som väntar, så att den som fyller reläet genom sina egna köer
   inte stänger någon annans; inget som väntar tas bort för att göra plats. Reläet håller högst
   10 000 enheter och minns högst 65 536 kvitterade kuverts hashar för alla tillsammans. När taket
   för enheter är nått får ett konto som har en enhet där en ny i stället för sin äldsta, och ett
   nytt konto får vänta (granskning 0138, fynd 2); 3 334 konton med tre enheter var fyller det. Alla
   köers kuvert ligger i en katalog, så att katalogerna inte växer med det en kö en gång har haft:
   som mest omkring 510 MB av volymen, uppmätt, och under 64 MiB minne (granskning 0138, fynd 1,
   `docs/brev/README.md`). En hämtning väntar högst 20 s, högst två i taget och en per konto och per adress, så att
   ett konto inte håller hälften av serverns fyra trådar (ägarbeslut 11). En engångsnyckel lämnas
   ut en gång; när de är slut går X3DH utan, som specen tillåter. Plånboken räknar X3DH bara för ett
   kuvert som är till den, nämner en förnyckel den har och har en basnyckel den inte sett, och högst
   600 begäranden i minuten per instans. Den håller högst 32 sessioner med enheter som användaren
   inte har sagt ja till, och en sådan trycker aldrig ut en session som användaren har sagt ja
   till; ett kuvert som inte öppnas skriver inte om plånbokens fil. Sidan väntar med växande paus
   efter ett tomt svar som kom direkt och efter ett fel, och öppnar högst så många kuvert som
   klienten tar. Det som inte har tak: en IPv6-användare med ett /48 har 65 536 adresser att räkna
   med, och reläet prövar inte hur mycket som är ledigt på volymen. Sedan steg 1b kostar varje kuvert
   plånboken två X25519 och en Ed25519-kontroll innan den vet om det är äkta. Ett kuvert som inte är
   till enheten kostar ingen, eftersom mottagaren prövas först, och ett vars innehåll inte öppnas
   kostar en X25519; allt inom sidans 600 begäranden i minuten. Räkningen av `send` är oförändrad: per adress, som efter fynd 3
   (`brev_relay_counts_sealed_letters_per_address`).
10. **Flikprocessen kan be, aldrig göra** (SPEC-J.2.7). Fönstrets process prövar själv manifestet,
    användarens svar, trycket, att fliken visas, fönstrets fokus och takten, och förseglar och
    öppnar bara för den origin den själv hämtade sidan från. En övertagen flikprocess kan som mest
    göra det dess egen sida redan fick göra.
11. **Inga brev i vila.** Sidan har ingen `storage`, och plånboken sparar aldrig en text
    (SPEC-J.2.8). Det som sparas är enhetens nycklar och sessionernas kedjor, i en fil som bara
    användaren kan läsa, bredvid identiteten (förslag SPEC-9.5.6; ägarbeslut 6). Den som tar filen
    kan läsa brev som kommer efter det, tills enheten återkallas (steg 5), men inget som kom före:
    kedjorna går bara framåt, och nycklar som använts är utplånade (`keys_are_wiped_on_drop`). Den
    som tar en upplåst dator med Brev öppet läser det som visas; det kan ingen budbärare hindra.
12. **Koden som körs är den som granskats.** Paketet är signerat, utgivarnyckeln pinnas och loggas,
    och bygget är reproducerbart (punkt 1). `messaging` ges aldrig i begränsat läge, utom för en
    sida vars utgivare bara saknar sin post i DNS (SPEC-7.4.7, beslut 36): där frågas den om som
    `identity`, frågan säger att utgivaren inte är bekräftad, och svaret gäller origin och hela
    nyckeln, så att en ny nyckel frågas på nytt. Den som tagit webbservern och byter nyckel får alltså
    en ny fråga och ingen enhet utan användarens ja; den som har utgivarens nyckel kan lämna ut en elak
    version utan fråga, som på en bekräftad sajt (`messaging_is_asked_for_an_unconfirmed_publisher_by_origin_and_key`,
    `messaging_is_never_granted_in_restricted_mode`). Efter ett uppslag som misslyckades (SPEC-7.4.8)
    ges den aldrig. Det som inte täcks i dag: loggen visar varje nyckel,
    inte varje paket, så en utgivare (eller den som har dess nyckel) kan lämna ut en elak version till
    en enda användare utan att det syns. En logg över paketens hash (som SPEC-7.6 för nycklar) är ett
    ägarbeslut (beslut 13).
13. **Metadata finns, och står i dokumentet.** Sedan steg 1b (dold avsändare, beslut 8) ser reläet
    mottagarens enhet, storleken i block om 160 byte, tiden och adressen begäran kom från, och inget
    annat av ett kuvert: inte avsändarens identitetsnyckel, enhet eller konto, inte sessionens id och
    inte om brevet är ett första, eftersom ett senare fylls ut lika långt
    (`spec_j_2_9_an_envelope_shows_its_recipient_and_not_its_sender`,
    `a_first_and_a_later_letter_are_as_long`). Kuverten på disken och loggen har inget av avsändaren
    (`brev_relay_keeps_and_logs_nothing_of_who_sent_a_letter`). Längden säger inte heller vem av en
    ID-tjänsts konton som skrev: certifikatet fylls ut som för det längsta namnet
    (`review_0111_the_length_does_not_tell_the_senders_name`). Ingen anslutning bär både enhetens
    bevis och ett brev: klienten skickar `send` och `keys` på en anslutning för sig
    (`brev_a_letter_goes_on_a_connection_of_its_own`), och reläet avslutar varje anslutning efter sitt
    svar utom efter en nonce (`brev_relay_ends_a_connection_after_every_answer_but_a_nonce`,
    `review_0111_a_proof_and_a_letter_share_no_connection`). Före granskning 0111 kunde ett brev gå på
    en anslutning som nyss bar mottagarens eller avsändarens bevis, och då visste reläet vilken enhet
    som skickade, också bakom NAT. Det som återstår är adressen och tiden, och adresserna i reläets
    minne. Se avsnittet sist under *Hur begränsas det*.
14. **Inget skydd mot en framtida kvantdator i steg 1.** X25519 går att knäcka med en tillräckligt
    stor kvantdator, och den som sparar kuvert i dag kan öppna dem då. Signal har PQXDH och SPQR
    (ML-KEM). Det kräver en ny crate och är ägarbeslut 2.
15. **Steg 2 flyttar texten ut ur sidan** (skiss i bilaga J.3; förslaget till bilaga K och dess egen
    hotanalys, `docs/reviews/hotanalys-forseglad-text.md`, gör skissen till importer och tester). Sidan flyttar handtag den inte kan
    läsa, och klientens granskade del ritar texten rakt in i display listen, som sidan aldrig läser
    (SPEC-6.1.1: modulen ritar inga pixlar och ser inga). Vägarna kvar, och vad som stänger dem:
    *mätning* – klienten svarar med höjden, aldrig bredden, och för högst fyra bredder per handtag;
    det som läcker är ungefär antalet rader, som storleken på kuvertet redan säger. *Skrivning* –
    klientens skrivruta tar tangenterna, och sidan får inga tangenter, ingen text och ingen tid för
    tangenttryck. *Vidarebefordran* – en konversation är en mottagarlista som användaren godkänt i
    klientens rad, och ett handtag går inte till någon utanför utan ett nytt ja där. *Sökning,
    sammanfattning och förhandsvisning* – görs av klienten eller av en läsare utan nät, lagring och
    klocka, vars enda utdata är pixlar som sidan inte ser, så att sidan inte kan fråga "finns ordet X"
    och få svaret. *Tid* – läsaren körs i fasta tidsluckor, så att dess arbete inte syns i sidans
    `dt_ms` eller `now_ms`; det är den svåraste vägen och prövas för sig. *Klartextformen* – en klient
    med förseglad text svarar `E_DENIED` på den för origin (SPEC-J.2.4), så en äldre eller elak
    version av sidan kan inte be om texten den vägen.
16. **Ett fall är sin egen värld** (SPEC-J.2.10, som SPEC-G.2.8). Nycklarna i ett konformansfall kommer
    från fallets frö och gäller ingenstans annars; ingen ID-tjänst litar på fallets tjänstenyckel.

### När reläet inte vet avsändaren (steg 1b)

Före steg 1b kunde reläet se vem som skrev. Ett första brev bar avsändarens identitetsnyckel i
klartext, och reläet kunde slå upp den bland sina nyckelpaket och få kontot. Sessionens id kopplade
sedan varje senare brev åt båda hållen till samma par. Reläet använde det aldrig: `send` krävde ingen
avsändare och räknades per adress (granskning 0109, fynd 3). Efter 1b har reläet inte uppgiften alls.

Det här ändras:

- **Reläet kan inte begränsa eller stänga av ett konto som skickar.** Det kan inte räkna per konto,
  inte ge främlingar en mindre kvot än kontakter och inte stoppa ett konto som skickar skräp. Det kunde
  det i praktiken inte heller i steg 1, men nu går det inte ens att bygga utan något nytt, som en
  leveransnyckel (beslut 21).
- **Det som håller i stället är detsamma som förut, och inte svagare:** 60 kuvert i minuten per adress
  (IPv6 per /64), högst 50 väntande från en adress i en kö och 1 000 i alla, 1 000 i en kö och 50 000
  på reläet, 120 frågor och nyckelpaket i minuten per adress, kroppar på högst 1 024 byte, samma kuvert
  bara en gång, och bara kuvert av den förseglade formen till en enhet som finns. Att registrera en
  enhet kräver som förut ett Vy-ID-certifikat från reläets egen ID-tjänst, och ett Vy-ID-konto kostar
  (tio om dygnet per adress). Testet `brev_relay_counts_sealed_letters_per_address` visar att gränserna
  per adress gäller förseglade brev från riktiga plånböcker.
- **Blockering och rapporter flyttar till mottagaren.** Bara mottagarens plånbok vet vem ett kuvert är
  från. Att blockera ett konto (CNT-003) görs där, och en rapport om skräp måste lämna ut avsändarens
  certifikat, som mottagaren har, uttryckligen. Det är steg 4.
- **Plånboken gör mer arbete per kuvert** (punkt 9), inom sidans takt.
- **Ett första brev syns inte på längden**, men `keys` följt av `send` från samma adress visar att
  någon där börjar skriva till en enhet.

Det här ändras inte:

- **Adressen och tiden.** En sida som hämtar sin kö med enhetens bevis och sedan skickar från samma
  adress visar reläet att någon på den adressen skickade något nu. Anslutningen visar det inte
  längre (granskning 0111, fynd 2), men bakom en mellanserver avslutar reläet bara mellanserverns
  anslutning, och klientens anslutning efter `fetch` hålls öppen om mellanservern gör det. Signal har
  samma läge och kallar tidsanalys och adresser "ongoing development".
- **Adresserna i minnet.** Reläet håller adressen för varje väntande kuvert i minnet, upp till 30
  dagar, för räkningen per kö. Den skrivs aldrig till disk
  (`review_0111_the_address_of_a_letter_is_never_on_the_disk`), men ett intrång i en server som kör
  läser adresserna som de väntande kuverten kom från.
- **Ett hemnätverk fyller vem som helsts kö** (granskning 0111, fynd 5): reläet räknar en IPv6-adress
  per /64, och tjugo /64 ur ett /56 lägger 1 000 kuvert i en kö. Ägarens ombud väntar på
  leveransnyckeln (beslut 21, steg 4) i stället för att räkna per /48. Reläet är på i provsajtens
  bild sedan den 16 december 2026 (beslut 20), så gränsen gäller där till dess; den stör att brev
  kommer fram, inte vad någon kan läsa (`review_0111_one_home_network_cannot_fill_a_queue`,
  ignorerat).
- **Mottagaren** står i kuvertet, och reläet måste veta den för att lägga kuvertet i rätt kö.

Avsändaren bevisas nu för mottagaren av två saker i kuvertet: enhetscertifikatet, som kontots nyckel
har signerat, och taggen, som bara avsändarens identitetsnyckel och mottagarens kan göra. Plånboken
prövar Vy-ID-certifikatet mot sin egen ID-tjänst, sina pinnar och tiden som förut (punkt 6). En session
tar bara kuvert vars avsändare är sessionens motpart, så ett inre brev kan inte flyttas till en annan
avsändares kuvert (`the_sender_is_proven_by_its_certificate_and_its_tag`). Mottagaren själv kan göra
ett kuvert som ser ut att komma från avsändaren, eftersom taggen bygger på DH mellan deras två nycklar.
Det är samma förnekbarhet som hos Signal, och det bevisar inget för någon annan.

## Test som bevisar begränsningen

Gröna i dag, i `crates/vy-brev/src/tests.rs` (spiken, `cargo test -p vy-brev`):

| Punkt | Test | Vad det visar |
| --- | --- | --- |
| 5 | `a_round_trip_both_ways`, `a_round_trip_without_a_one_time_prekey` | X3DH och Double Ratchet åt båda hållen, med och utan engångsnyckel, tomma och längsta texten |
| 5 | `out_of_order_delivery` | första brev i valfri ordning, och en gammal kedja som kommer efter en ny |
| 5, 8 | `a_replay_is_rejected` | samma kuvert igen, ett överhoppat igen, och ett första brev igen till enheten, avvisas; sessionen är hel efteråt |
| 5, 8 | `a_tampered_byte_is_rejected` | varje bit i ett första och ett senare kuvert vänd för sig, kapade och förlängda kuvert: inget öppnas, ingen engångsnyckel går åt |
| 8, 9 | `skipped_message_keys_are_capped` | en lucka på 1 001 avvisas utan ändring; 1 000 går; lagret stannar vid 1 000 och de äldsta går först |
| 2, 11 | `keys_are_wiped_on_drop` | varje hemlig byte i en session och en enhet är noll när den släpps, räknat byte för byte |
| 3, 5 | `a_wrong_recipient_cannot_open` | en annan enhet kan inte öppna, inte heller när kuvertet adresseras om till den; en annan session inte heller |
| 5, 9 | `a_one_time_prekey_is_used_once` | reläet lämnar ut varje engångsnyckel en gång; en som används två gånger avvisas |
| 5 | `a_rotated_signed_prekey_still_takes_messages_on_their_way` | den förra förnyckeln tar emot brev på väg; den före den gör det inte |
| 3, 5 | `a_publication_holds_only_for_its_relay_and_challenge` | en publicering gäller bara sin origin och fråga; varje signerad bit vänd faller; en bytt engångsnyckel ger ett brev som inte öppnas |
| 3 | `a_proof_holds_only_for_its_device_relay_and_challenge` | beviset för kön gäller bara sin enhet, origin och fråga |
| 2, 6 | `a_device_certificate_holds_only_for_its_account` | ett enhetscertifikat med en annan kontonyckel eller en annan identitetsnyckel faller |
| 8 | `a_key_of_low_order_is_refused` | en publik nyckel av låg ordning ger `BadKey` |
| 5, 8 | `a_message_under_the_signed_prekey_is_refused` | ett kuvert under den signerade förnyckeln, som reläet känner, till den som skrev först innan något svar kommit: avvisas utan panik, och sessionen är hel |
| 8, 9 | `the_envelope_is_versioned_and_length_checked` | version, typ och längder prövas innan något räknas |
| 13 | `padding_hides_the_length_within_a_block` | längden syns bara i block om 160 byte |
| 5, 8 | `property_random_and_mangled_envelopes_never_open` | slumpade byte och slumpvis ändrade kuvert: ingen panik, inget öppnas, de äkta öppnas efteråt |
| 5 | `property_random_conversations_open_each_message_once` | ett relä som fördröjer, kastar, sorterar om och dubblerar: varje kuvert öppnas en gång med sin text |

Gröna sedan steg 1 (`docs/brev/README.md`, "Leveranssteg"):

| Punkt | Test | Var |
| --- | --- | --- |
| 2, 10 | `brev_wallet_device_keys_never_leave_the_thread` | `crates/vy-id` |
| 2, 10 | `spec_j_2_7_the_main_process_tries_the_form_again` | `crates/vy-shell` (`shell/brev.rs`) |
| 2, 10 | `spec_j_2_7_the_main_process_decides_and_asks_only_after_its_own_press` | `crates/vy-cli` (`brev_shell_tests.rs`) |
| 3 | `brev_wallet_seals_and_opens_only_for_the_origin_it_fetched` | `crates/vy-id` |
| 3 | `spec_j_2_2_msg_device_is_tried_in_order`, `spec_j_2_2_msg_imports_need_a_1_7_manifest` | `crates/vy-runtime` |
| 3 | `spec_j_2_1_asked_at_the_first_msg_device_and_answered_by_the_wallet` (publiceringen gäller bara sidans origin) | `crates/vy-cli` |
| 4 | `brev_new_peer_needs_a_yes_in_the_clients_row` | `crates/vy-cli` (`brev_shell_tests.rs`; står där och inte i `vy-shell`, som identitetens tester, eftersom den lådan är nära sin storlek) |
| 4 | `spec_j_2_3_msg_seal_needs_messaging_and_its_form`, `spec_j_2_4_msg_open_needs_messaging_and_never_a_press` | `crates/vy-runtime` |
| 4 | `spec_11_3_11_the_questions_of_brev` | `crates/vy-shell` (`chrome.rs`) |
| 6 | `brev_wallet_pins_a_peers_account_key_and_reports_a_change`, `brev_wallet_trusts_only_its_own_id_service` | `crates/vy-id` |
| 6 | `brev_wallet_opens_a_pinned_key_with_a_certificate_that_has_run_out`, `brev_wallet_refuses_a_new_contact_with_a_certificate_that_has_run_out` (beslut 17) | `crates/vy-id` |
| 9 | `brev_relay_queue_has_a_cap_and_a_ttl`, `brev_relay_waiting_fetches_are_bounded`, `brev_relay_hands_out_each_one_time_prekey_once`, `brev_relay_reads_at_most_a_kilobyte_over_a_socket` | `crates/vy-serve` |
| 9 | `brev_relay_counts_senders_queues_and_the_whole`, `review_0109_a_stranger_cannot_fill_a_queue_from_one_address`, `review_0109_the_relay_counts_a_v6_network_as_one` (fynd 3) | `crates/vy-serve` |
| 9 | `review_0113_one_sender_cannot_fill_the_whole_relay`, `brev_relay_keeps_a_promise_to_each_queue_when_it_is_full` (granskning 0113, fynd 2); `review_0113_the_relays_devices_fit_its_own_budget`, `brev_relay_holds_at_most_max_devices`, `brev_relay_remembers_at_most_max_seen_hashes` (fynd 3); `brev_relay_moves_the_files_of_before` (granskning 0138, fynd 1) | `crates/vy-serve` |
| 9 | `a_full_relay_is_said_as_such` (granskning 0138, fynd 2) | `modules/brev` |
| 9 | `review_0109_one_account_cannot_push_out_every_session` (fynd 2) | `crates/vy-id` |
| 9 | `an_empty_answer_at_once_is_followed_by_a_pause`, `an_offline_page_tries_again_after_a_pause_and_at_a_press`, `every_envelope_is_fetched_also_past_sixteen`, `review_0109_an_empty_answer_at_once_is_not_asked_again_at_once`, `review_0109_an_envelope_not_taken_now_is_fetched_again` (fynd 4) | `modules/brev` |
| 2, 6 | `review_0109_a_new_device_of_a_known_account_is_shown`, `brev_relay_a_new_device_replaces_the_old`, `a_new_device_is_marked_until_the_user_has_written`, `a_letter_to_a_replaced_device_fetches_the_new_bundle`, `a_replaced_device_says_so_and_can_take_it_back` (fynd 1) | `crates/vy-id`, `crates/vy-serve`, `modules/brev` |
| 6 | `brev_relay_registers_a_certificate_at_most_a_day_past_its_time`, `review_0109_the_relay_registers_only_a_certificate_in_its_time` (fynd 7) | `crates/vy-serve` |
| 9, 12 | `brev_relay_is_off_unless_it_is_turned_on` (reläet av som standard, beslut 20) | `crates/vy-serve` |
| 11, 13 | `review_0109_brev_two_clients_through_one_relay`, `review_0109_brev_relay_logs_no_body_and_no_key` | `crates/vy-serve` |
| 9 | `spec_j_2_6_sixteen_waiting_and_six_hundred_a_minute`, `spec_j_2_5_each_request_has_one_answer`, `spec_9_3_6_brev_is_charged_per_byte_it_reads` | `crates/vy-runtime` |
| 5, 9 | `brev_relay_queue_has_a_cap_and_a_ttl` (det som inte är ett kuvert av formen tas inte emot), `brev_relay_refuses_what_is_not_signed` (hämta, kvittera och radera kräver enhetens bevis) | `crates/vy-serve` |
| 11, 13 | `brev_relay_carries_a_letter_and_never_holds_its_text`, `brev_relay_delete_removes_queue_and_keys` | `crates/vy-serve` |
| 11 | `brev_wallet_keeps_keys_and_sessions_never_messages`, `brev_the_wallet_thread_seals_opens_and_forgets_at_a_logout` | `crates/vy-id` |
| 1, 11 | `manifest_asks_for_no_storage` | `modules/brev` |
| 12 | `messaging_is_never_granted_in_restricted_mode`, `spec_j_2_1_messaging_is_capability_eight`, `spec_8_2_6_messaging_needs_abi_1_7_and_a_question` | `crates/vy-cli`, `crates/vy-runtime`, `crates/vy-manifest` |
| 16 | `spec_j_2_10_a_case_answers_brev` (två användare, nycklarna ur fallets frö) | `crates/vy-cli` |

Gröna sedan steg 1b (dold avsändare, `docs/brev/README.md`, "Steg 1b"):

| Punkt | Test | Var |
| --- | --- | --- |
| 13 | `spec_j_2_9_an_envelope_shows_its_recipient_and_not_its_sender`, `a_first_and_a_later_letter_are_as_long` | `crates/vy-brev` |
| 5, 6 | `the_sender_is_proven_by_its_certificate_and_its_tag` | `crates/vy-brev` |
| 6, 13 | `brev_wallet_an_envelope_names_its_sender_inside_only` | `crates/vy-id` |
| 9 | `brev_wallet_a_long_letter_fits_the_relay_while_name_and_host_are_short` (beslut 18) | `crates/vy-id` |
| 11, 13 | `brev_relay_keeps_and_logs_nothing_of_who_sent_a_letter` | `crates/vy-serve` |
| 9 | `brev_relay_counts_sealed_letters_per_address` | `crates/vy-serve` |
| 8, 9 | `spec_j_2_4_the_abi_takes_the_envelopes_the_wallet_reads` | `crates/vy-cli` |

Gröna sedan granskning 0111:

| Punkt | Test | Var |
| --- | --- | --- |
| 4 | `spec_j_2_4_an_account_is_a_request_until_the_user_writes_to_it`, `review_0111_a_strangers_text_after_page_data_is_still_a_request` | `crates/vy-id` |
| 13 | `brev_a_letter_goes_on_a_connection_of_its_own` | `crates/vy-proto` |
| 13 | `brev_relay_ends_a_connection_after_every_answer_but_a_nonce`, `review_0111_a_proof_and_a_letter_share_no_connection`, `review_0111_the_address_of_a_letter_is_never_on_the_disk` | `crates/vy-serve` |
| 13 | `the_room_of_an_account_cert_hides_its_length` | `crates/vy-brev` |
| 13 | `review_0111_the_length_does_not_tell_the_senders_name` | `crates/vy-id` |
| 11 | `brev_a_file_the_wallet_does_not_read_is_said_to_the_user` (en plånboksfil från steg 1 sägs i klientens rad) | `crates/vy-id` |

Inte skrivna, och var de ska stå när steget byggs:

| Punkt | Test | Var |
| --- | --- | --- |
| 15 | Steg 2 har en egen hotanalys med sina tester: `docs/reviews/hotanalys-forseglad-text.md`, för förslaget till bilaga K (`docs/brev/bilaga-K-forslag.md`) | steg 2, bilaga K |
