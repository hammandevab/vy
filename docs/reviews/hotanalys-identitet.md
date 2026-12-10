# Hotanalys: Vy-ID steg 1 (`vy-id` och `/_vy/id/` i `vy-serve`)

Skriven av byggagenten. CLAUDE.md kräver en hotanalys för en ny ABI-import. Steg 1 är ingen import
och ändrar ingenting i klienten eller ABI:t, men det är första gången `vy-serve` tar emot något som
har med lösenord och nycklar att göra och sparar något om människor, så det får en ändå. Bakgrunden
står i `docs/identitet/README.md`. Testerna som nämns finns och är gröna.

## Vad

En `vy-serve` som startas med en katalog för konton (`--id-dir`) blir en ID-tjänst. Den tar emot
åtta slags anrop under `/_vy/id/`, alla `POST` med en binär kropp på högst 1 024 byte, och visar sin
publika nyckel på `/.well-known/vy-id`.

Ett konto är ett namn, ett nummer och en Ed25519-nyckel, identiteten, som görs i klienten. Tjänsten
sparar identiteten bara låst under en nyckel som räknas fram ur lösenordet i klienten (Argon2id,
sedan ChaCha20-Poly1305), och den publika halvan av en andra nyckel ur samma räkning, som klienten
bevisar lösenordet med. Tjänsten signerar ett certifikat på sju dagar som säger att nyckeln hör till
kontot.

Den som vill veta vem någon är får ett intyg: certifikatet och identitetens signatur över sajtens
adress och en fråga. `vy_id::verify_assertion` kontrollerar det utan någon hemlighet.

Det som är nytt att skydda:

- lösenorden, som aldrig ska lämna klienten,
- identiteterna, som aldrig ska finnas olåsta någon annanstans än i klienten,
- tjänstens egen nyckel (`issuer.key`), som alla certifikat hänger på,
- och servern själv, som nu tar emot kroppar från vem som helst och skriver till disk.

## Vem kan missbruka

1. **Den som kommer över tjänstens filer**, genom ett intrång, en säkerhetskopia eller en
   felkonfigurerad volym.
2. **Den som lyssnar på eller sparar trafik**, eller läser serverns logg, och spelar upp en begäran
   igen.
3. **Den som gissar lösenord** mot tjänsten, ett namn i taget eller många.
4. **Den som vill veta vilka namn som finns.**
5. **En sajt som fått ett intyg** och vill använda det mot en annan sajt, eller en gång till.
6. **Den som skickar skräp eller väldigt mycket**, för att fälla servern, fylla minnet eller disken,
   eller ta alla konton.
7. **En falsk eller ohederlig ID-tjänst**, som vill få klienten att räkna lösenordet billigt eller
   ta emot ett certifikat för fel nyckel.
8. **Den som tar ett namn** för att se ut som någon annan eller som tjänsten själv.
9. **Den som låser ute en annan** genom att med flit skriva fel lösenord för dennes namn.
10. **Den som driver tjänsten.**
11. **Den som läser identitetsfilen** på användarens dator.
12. **Den som väntar på att tjänsten tappar sina filer**: en start utan volymen, en rad som gått
    förlorad, två tjänster på samma katalog. Då är ett namn ledigt igen, och den som tar det ser ut
    som den förra ägaren.

## Hur begränsas det

1. **Kontofilen räcker inte för att logga in.** `accounts.log` har inga lösenord och inga olåsta
   nycklar: bara salt, två publika nycklar och den låsta identiteten. Inloggning kräver en signatur
   med en nyckel som bara lösenordet ger, så en kopia av filen släpper inte in någon. Den som har
   filen kan gissa lösenord på egen maskin, och varje gissning kostar då en Argon2id-räkning med 64
   MiB och tre varv. Filerna skrivs för ägaren ensam (0600). **Det gäller kontofilen, inte
   `issuer.key`**, som ligger i samma katalog: den som har den skriver ett certifikat för vilket
   namn som helst, och en sidas server tror på det (se "Vad som inte är prövat").

2. **Inget som avlyssnats går att använda igen.** Varje begäran som ändrar eller lämnar ut något
   signeras över en nonce som tjänsten själv gjorde högst två minuter tidigare och tar en enda gång.
   En nonce från före en omstart tas inte alls, eftersom tjänsten då har glömt vilka som var
   tagna. Varje signerad sak börjar med en egen etikett, så en signatur för en förnyelse kan inte
   användas som en för att ta bort kontot. Varje begäran har dessutom tjänstens värdnamn under
   signaturen, och ett certifikat har det i sig, så det som gjorts för en tjänst gäller inte hos en
   annan. (En nonce är tjänstens egen och kontrolleras bara av den.)
   Lösenordet finns inte i någon begäran. Servern loggar metod, adress och status, aldrig en kropp.

3. **Gissningar mot tjänsten bromsas.** Fyra fel i rad för ett namn är fria. Från det femte måste
   namnet vänta 30 sekunder, sedan dubbelt så länge för varje nytt fel, högst en timme, och under
   väntan prövas ingen inloggning, inte heller med rätt lösenord. Felen för ett namn som är någons
   räknas i kontot självt: de är aldrig fler än kontona, och ingen kan få dem glömda eller oräknade
   genom att gissa på andra namn. Namn som inte är någons räknas i en egen tabell om 65 536, så att
   de väntar som de andra; är den full får det namn vars väntan tar slut först lämna plats. Därtill
   tar tjänsten högst 120 anrop i minuten från en adress, och ett IPv6-nät (de första 64 bitarna)
   räknas som en adress.

4. **Ett namn som inte finns svarar som ett som finns.** `params` ger ett salt som är detsamma
   varje gång för samma namn och som inte går att skilja från ett riktigt utan tjänstens nyckel.
   Saltet räknas fram för varje namn, också de som har konto, så att svaret tar lika lång tid.
   Kostnaden är tjänstens egen och densamma för alla: ett konto eller ett nytt lösenord med en
   annan kostnad nekas, så kostnaden säger inget om namnet. `login` kontrollerar en signatur också
   för ett okänt namn och svarar med samma vägran. Ett borttaget konto svarar som ett okänt.
   Undantaget är `register`, som måste säga att ett namn är upptaget (högst tio gånger om dygnet
   per adress). Två skillnader finns kvar, se "Vad som inte är prövat".

5. **Ett intyg gäller en sajt och en fråga.** Identiteten signerar sajtens adress och frågan
   tillsammans med certifikatet. En annan adress, en annan fråga eller en enda ändrad byte gör att
   signaturen inte håller. Tjänstens egen `check` tar frågan en gång, och jämför mot det värdnamn
   sajten startades med, aldrig mot ett namn i begäran.

6. **Servern läser lite och håller lite.** En kropp över 1 024 byte läses inte (413), och inte en
   utan angiven längd (411). Varje kropp tolkas med en läsare som aldrig går utanför sina byte.
   Tjänsten har högst 100 000 konton, tar högst tio nya konton per adress och dygn, och minns högst
   65 536 av varje sak den räknar med (tagna nonces, adresser, okända namn som misslyckats); när
   ett minne för nonces eller adresser är fullt glöms det som har gått ut, och finns ändå ingen
   plats nekas den nya. Ett lösenord kan bytas högst en gång i minuten per konto, eftersom varje
   byte skriver om kontofilen. Bakom en proxy räknas adressen i `X-Real-IP`; en begäran med två
   sådana huvuden har ett som någon annan skrev, och då tros ingen av dem.

7. **Klienten tar inte tjänsten på orden.** Tjänsten säger vad ett lösenord kostar att räkna om,
   men klienten räknar inte svagare än 19 MiB och två varv eller tyngre än 1 GiB och tio varv, vad
   tjänsten än begär, varken vid inloggning, nytt konto eller nytt lösenord. Den godtar bara en
   nyckelfil som nämner den värd den själv frågade, och bara ett certifikat som är signerat med
   den nyckeln, är för namnet den bad om och för nyckeln den själv håller. En identitet signerar
   adressen den blev ombedd att signera eller ingenting: en adress som är för lång klipps inte.
   Det en tjänst säger när den nekar visas utan styrtecken.

8. **Namn har en stavning.** Bara `a`–`z`, `0`–`9` och `_`, så inga versaler och inga tecken ur
   andra alfabet. Fjorton namn som låter som tjänsten själv (`admin`, `support`, `system` med
   flera) går inte att ta. Ett borttaget kontos namn förblir upptaget. Tecken som liknar varandra
   finns kvar (`l` och `1`, `o` och `0`, `rn` och `m`).

9. **Utlåsningen drabbar bara nya inloggningar.** Den som redan är inloggad förnyar sitt certifikat
   med identiteten, utan lösenord, och märker inte att någon skriver fel lösenord för namnet.

10. **Den som driver tjänsten kan inte läsa lösenord eller identiteter**, av samma skäl som i
    punkt 1. Men den kan utfärda ett certifikat för vilket namn som helst med en egen nyckel. Det
    går inte att bygga bort: tjänsten är den som sidor litar på. Se "Vad som inte är prövat".

11. **Identitetsfilen är kontot.** `vy-cli id` skriver den för ägaren ensam, också över en fil som
    fanns och var läsbar för fler, och säger det i sin hjälptext. En fil vars nyckel inte stämmer
    med sitt certifikat läses inte. Hur klienten ska förvara identiteten bestäms i steg 2.

12. **Ett namn blir inte ledigt av misstag.**
    - *Kontots nummer ger tjänsten.* Numret är det en sidas server sparar under, och det är inte
      hemligt. Ingen kan be om ett visst nummer, så ett nummer som blivit ledigt kan inte tas.
      En server sparar under tjänst och nummer tillsammans (README).
    - *En halv rad förstör inte nästa.* Ett konto som skrivs efter en rad som klippts av börjar på
      en ny rad, och ett skrivfel tar bort det halva som hann skrivas. Går början av en trasig
      rad att läsa förblir dess namn och nummer upptagna. Ett andra konto med ett namn som redan
      finns i filen tas inte.
    - *En katalog har en tjänst.* Tjänsten håller en låsfil; en andra tjänst på samma katalog
      startar inte.
    - *Ingen ID-tjänst på Railway utan volym.* Där är en katalog utan volym ny vid varje version.
      Servern är ID-tjänst först när Railway säger att en volym rymmer katalogen.
    - *Saknas nyckeln medan kontona finns* görs ingen ny: sajten startar utan ID-tjänst och loggen
      säger varför.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1 filerna räcker inte | `the_service_never_has_the_password_or_the_key`, `a_removed_account_is_nobody` (`vy-id`) |
| 2 inget går att använda igen | `a_request_sent_again_is_refused`, `a_signature_for_one_purpose_is_not_one_for_another`, `the_accounts_are_there_after_a_restart` (en nonce från före omstarten) |
| 3 gissningar bromsas | `a_name_that_fails_must_wait`, `the_service_has_limits`, `review_0065_a_name_must_wait_also_when_the_table_of_failures_is_full`, `review_0065_a_name_s_failures_are_not_forgotten_when_other_names_fail`, `a_name_that_is_nobodys_is_counted_also_when_the_table_is_full` |
| 3 ett IPv6-nät är en adress | `review_0065_the_addresses_of_one_ipv6_network_share_a_limit`, `an_asker_is_counted_by_its_network` |
| 4 okända namn | `a_wrong_password_and_no_account_look_alike`, `a_removed_account_is_nobody`, `review_0065_no_account_a_removed_one_and_a_wrong_password_answer_alike`, `review_0065_how_a_password_becomes_a_key_does_not_say_whether_there_is_an_account`, `review_0065_a_name_without_an_account_is_answered_as_fast_as_one_with` |
| 5 en sajt och en fråga | `an_assertion_holds_for_its_origin_and_challenge_only`, `the_service_says_who_an_assertion_is_from`, `the_service_signs_as_the_site_and_not_as_a_request_s_host` (`vy-serve`, `tests/id.rs`) |
| 5 certifikatets tid och utfärdare | `a_certificate_is_believed_from_a_trusted_service_in_its_time` |
| 6 läser lite | `a_request_that_is_not_a_small_post_is_refused_unread` (`vy-serve`), `bytes_of_any_kind_are_answered`, `the_service_has_limits`, `a_new_password_seals_the_same_key` (en gång i minuten) |
| 6 adressen | `the_limits_count_by_the_address_a_proxy_wrote_only_behind_one`, `review_0065_an_address_a_caller_wrote_before_the_proxy_s_is_not_counted_by`, `review_0065_behind_a_proxy_askers_without_an_address_share_one_limit` (`vy-serve`) |
| 7 klienten tar inte tjänsten på orden | `a_client_does_not_take_a_service_at_its_word` (också kostnaden tjänsten säger), `review_0065_a_client_takes_only_what_is_its_own`, `review_0065_an_assertion_is_never_made_over_a_cut_origin`, `review_0065_what_a_service_says_is_shown_without_control_characters` |
| 5 två nycklar för en tjänst | `review_0065_a_certificate_by_any_trusted_key_of_its_service_holds` |
| 8 namn | `a_name_has_one_spelling`, `the_service_has_limits` (`admin`), `a_removed_account_is_nobody` |
| 9 utlåsningen | `a_name_that_fails_must_wait` (förnyelsen under väntan) |
| 11 identitetsfilen | `an_identity_file_is_whole_or_nothing`, `an_account_from_the_command_line`, `review_0065_an_identity_written_over_a_file_that_was_there_is_its_owner_s_alone` (`vy-cli`) |
| 12 numret är tjänstens | `review_0065_the_service_gives_an_account_its_number`, `the_service_gives_each_account_its_number` |
| 12 en halv rad | `review_0065_an_account_made_after_a_torn_line_is_there_after_a_restart`, `review_0065_one_name_is_one_account_also_in_a_file_that_says_otherwise` |
| 12 en katalog, en tjänst | `review_0065_two_services_on_one_directory_lose_no_account`, `a_directory_is_one_services_and_a_service_has_a_name`, `review_0065_a_site_without_a_name_is_no_service_or_has_one` (`vy-serve`) |
| 12 Railway utan volym | `on_railway_without_a_volume_the_site_is_no_id_service` (`vy-serve`) |
| allt över HTTP | `an_account_is_made_opened_and_kept_over_http`, `review_0065_the_server_as_the_image_starts_it` (`vy-serve`) |
| nyckeln får inte bytas tyst | `the_accounts_are_there_after_a_restart` (nyckeln borta, kontona kvar: ingen tjänst), `review_0065_the_server_as_the_image_starts_it` (sajten serveras ändå, utan ID-tjänst och utan ny nyckel) |

## Vad som inte är prövat

- **Tjänstens nyckel är den svaga punkten.** Den som får `issuer.key` kan utfärda certifikat för
  vem som helst, och det finns ännu inget sätt att byta nyckel eller dra in certifikat. Nyckeln
  ligger i en fil på volymen. Ett sätt att rotera den, som för utgivarnycklar (SPEC-7.4.4), hör
  till steg 2.
- **Svaga lösenord faller mot den som har filen.** Tio tecken är ett golv, inte en garanti, och
  inget kontrolleras mot listor över läckta lösenord. Steg 3 (BankID eller liknande) är det riktiga
  svaret.
- **Ett glömt lösenord går inte att återställa**, och det finns ingen e-post eller annan väg
  tillbaka.
- **Adressen kommer från Railways proxy** (`X-Real-IP`). Railways dokumentation säger att kanten
  sätter huvudet; att den ersätter ett som anroparen skickat står bara i ett svar i deras forum.
  Servern tror därför inte på en begäran med två, men en proxy som släpper igenom anroparens enda
  huvud orört kan inget test hos oss avslöja. En angripare med många adresser (flera IPv4-adresser
  eller flera IPv6-nät) går förbi gränserna per adress; kvar finns gränsen per namn och taket på
  antalet konton. Den som har många adresser kan också ta alla 100 000 platser, och fylla tabellen
  över adresser så att nya adresser nekas en minut.
- **Två skillnader mellan ett namn med konto och ett utan finns kvar.** Höjs tjänstens kostnad
  behåller gamla konton sin tills lösenordet byts, och `params` visar då vilka namn som är gamla
  konton. Och ett okänt namn som trängts ut ur en full tabell väntar inte, vilket ett riktigt
  alltid gör; det kräver att någon håller 65 536 namn väntande.
- **En stulen identitetsfil går inte att spärra.** Tjuven förnyar certifikatet för alltid och kan
  byta lösenordet. Att ägaren byter lösenord hjälper inte: nyckeln är densamma. Att byta ett
  kontos nyckel, och tjänstens egen, hör till steg 2.
- **En falsk tjänst får gissa billigt.** Den som lurar någon att logga in hos sig väljer salt och
  kostnad (lägst 19 MiB och två varv, det klienten går med på) och får en nyckel att pröva
  gissningar mot på egen maskin. Skyddet är att klienten bara talar med den värd användaren själv
  angav, och golvet för kostnaden.
- **Värdnamnet går inte att byta utan vidare.** Det står i varje certifikat och under varje
  signatur. Byter sajten namn slutar alla sparade identiteter att gälla; kontona finns kvar och
  öppnas med namn och lösenord.
- **Ett lösenordsbyte eller en borttagning skriver om hela kontofilen** medan andra anrop väntar:
  0,65 s med 100 000 konton på granskarens maskin. Det märks först när kontona är många.
- **Anslutningar som tiger** upptar serverns trådar, som för rummen (`hotanalys-rum.md`).
- **Windows:** identitetsfilen och tjänstens filer får inget eget skydd där.
- **Utlåsning med flit** hindrar en användare från att logga in på en ny dator så länge någon
  fortsätter att skriva fel.
- **Ett borttaget kontos sista certifikat** håller hos andra servrar tills det går ut, högst sju
  dagar. `vy-serve`s egen `check` nekar genast.
- **Gränserna ligger i minnet.** En omstart nollställer väntan efter fel lösenord och räkningen per
  adress.
- **Lösenord normaliseras inte.** Samma tecken skrivet på två sätt i Unicode ger två lösenord. Det
  kan märkas på en annan dator.
- **Tid mäts bara i ett test.** Okända namn kostar en signaturkontroll som kända vid `login`, och
  `params` räknar fram ett salt för alla namn; ett test mäter att `params` tar lika lång tid inom
  tjänsten. Ingen har mätt svarstider över nätet.
- **Ingen utomstående har granskat detta**, och krypteringen är inte granskad av någon med det som
  yrke. Byggstenarna är kända bibliotek (`ed25519-dalek`, `argon2`, `ring`); hur de är hopsatta är
  vårt eget.
