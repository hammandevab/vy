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

## Hur begränsas det

1. **Filerna räcker inte för att logga in.** `accounts.log` har inga lösenord och inga olåsta
   nycklar: bara salt, två publika nycklar och den låsta identiteten. Inloggning kräver en signatur
   med en nyckel som bara lösenordet ger, så en kopia av filen släpper inte in någon. Den som har
   filen kan gissa lösenord på egen maskin, och varje gissning kostar då en Argon2id-räkning med 64
   MiB och tre varv (minst 19 MiB och två varv godtas, både av klienten och av tjänsten). Filerna
   skrivs för ägaren ensam (0600).

2. **Inget som avlyssnats går att använda igen.** Varje begäran som ändrar eller lämnar ut något
   signeras över en nonce som tjänsten själv gjorde högst två minuter tidigare och tar en enda gång.
   En nonce från före en omstart tas inte alls, eftersom tjänsten då har glömt vilka som var
   tagna. Varje signerad sak börjar med en egen etikett och tjänstens värdnamn, så en signatur för
   en förnyelse kan inte användas som en för att ta bort kontot, och inte hos en annan tjänst.
   Lösenordet finns inte i någon begäran. Servern loggar metod, adress och status, aldrig en kropp.

3. **Gissningar mot tjänsten bromsas.** Fyra fel i rad för ett namn är fria. Från det femte måste
   namnet vänta 30 sekunder, sedan dubbelt så länge för varje nytt fel, högst en timme, och under
   väntan prövas ingen inloggning, inte heller med rätt lösenord. Därtill tar tjänsten högst 120
   anrop i minuten från en adress.

4. **Ett namn som inte finns svarar som ett som finns.** `params` ger ett salt som är detsamma
   varje gång för samma namn och som inte går att skilja från ett riktigt utan tjänstens nyckel.
   `login` kontrollerar en signatur också för ett okänt namn och svarar med samma vägran. Ett
   borttaget konto svarar som ett okänt. Undantaget är `register`, som måste säga att ett namn är
   upptaget.

5. **Ett intyg gäller en sajt och en fråga.** Identiteten signerar sajtens adress och frågan
   tillsammans med certifikatet. En annan adress, en annan fråga eller en enda ändrad byte gör att
   signaturen inte håller. Tjänstens egen `check` tar frågan en gång, och jämför mot det värdnamn
   sajten startades med, aldrig mot ett namn i begäran.

6. **Servern läser lite och håller lite.** En kropp över 1 024 byte läses inte (413), och inte en
   utan angiven längd (411). Varje kropp tolkas med en läsare som aldrig går utanför sina byte.
   Tjänsten har högst 100 000 konton, tar högst tio nya konton per adress och dygn, och minns högst
   65 536 av varje sak den räknar med (tagna nonces, adresser, namn som misslyckats); när ett minne
   är fullt glöms det som har gått ut, och finns ändå ingen plats nekas den nya. Ett lösenord kan
   bytas högst en gång i minuten per konto, eftersom varje byte skriver om kontofilen.

7. **Klienten tar inte tjänsten på orden.** Den räknar inte ett lösenord svagare än 19 MiB och två
   varv eller tyngre än 1 GiB och tio varv, vad tjänsten än begär. Den godtar bara en nyckelfil som
   nämner den värd den själv frågade, och bara ett certifikat som är signerat med den nyckeln, är
   för namnet den bad om och för nyckeln den själv håller.

8. **Namn har en stavning.** Bara `a`–`z`, `0`–`9` och `_`, så inga versaler eller tecken som liknar
   andra. Fjorton namn som låter som tjänsten själv (`admin`, `support`, `system` med flera) går
   inte att ta. Ett borttaget kontos namn förblir upptaget.

9. **Utlåsningen drabbar bara nya inloggningar.** Den som redan är inloggad förnyar sitt certifikat
   med identiteten, utan lösenord, och märker inte att någon skriver fel lösenord för namnet.

10. **Den som driver tjänsten kan inte läsa lösenord eller identiteter**, av samma skäl som i
    punkt 1. Men den kan utfärda ett certifikat för vilket namn som helst med en egen nyckel. Det
    går inte att bygga bort: tjänsten är den som sidor litar på. Se "Vad som inte är prövat".

11. **Identitetsfilen är kontot.** `vy-cli id` skriver den för ägaren ensam och säger det i sin
    hjälptext. En fil vars nyckel inte stämmer med sitt certifikat läses inte. Hur klienten ska
    förvara identiteten bestäms i steg 2.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| 1 filerna räcker inte | `the_service_never_has_the_password_or_the_key`, `a_removed_account_is_nobody` (`vy-id`) |
| 2 inget går att använda igen | `a_request_sent_again_is_refused`, `a_signature_for_one_purpose_is_not_one_for_another`, `the_accounts_are_there_after_a_restart` (en nonce från före omstarten) |
| 3 gissningar bromsas | `a_name_that_fails_must_wait`, `the_service_has_limits` |
| 4 okända namn | `a_wrong_password_and_no_account_look_alike`, `a_removed_account_is_nobody` |
| 5 en sajt och en fråga | `an_assertion_holds_for_its_origin_and_challenge_only`, `the_service_says_who_an_assertion_is_from`, `the_service_signs_as_the_site_and_not_as_a_request_s_host` (`vy-serve`, `tests/id.rs`) |
| 5 certifikatets tid och utfärdare | `a_certificate_is_believed_from_a_trusted_service_in_its_time` |
| 6 läser lite | `a_request_that_is_not_a_small_post_is_refused_unread` (`vy-serve`), `bytes_of_any_kind_are_answered`, `the_service_has_limits`, `a_new_password_seals_the_same_key` (en gång i minuten) |
| 6 adressen | `the_limits_count_by_the_address_a_proxy_wrote_only_behind_one` (`vy-serve`) |
| 7 klienten tar inte tjänsten på orden | `a_client_does_not_take_a_service_at_its_word` |
| 8 namn | `a_name_has_one_spelling`, `the_service_has_limits` (`admin`), `a_removed_account_is_nobody` |
| 9 utlåsningen | `a_name_that_fails_must_wait` (förnyelsen under väntan) |
| 11 identitetsfilen | `an_identity_file_is_whole_or_nothing`, `an_account_from_the_command_line` (`vy-cli`) |
| allt över HTTP | `an_account_is_made_opened_and_kept_over_http` (`vy-serve`) |
| nyckeln får inte bytas tyst | `the_accounts_are_there_after_a_restart` (nyckeln borta, kontona kvar: startar inte) |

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
- **Adressen kommer från Railways proxy** (`X-Real-IP`). Att den skriver över det en anropare
  skickar är Railways löfte, inte något vårt test kan visa. En angripare med många adresser, till
  exempel ett helt IPv6-nät, går förbi gränserna per adress; kvar finns gränsen per namn och taket
  på antalet konton. Den som har många adresser kan också ta alla 100 000 platser.
- **Utlåsning med flit** hindrar en användare från att logga in på en ny dator så länge någon
  fortsätter att skriva fel.
- **Ett borttaget kontos sista certifikat** håller hos andra servrar tills det går ut, högst sju
  dagar. `vy-serve`s egen `check` nekar genast.
- **Gränserna ligger i minnet.** En omstart nollställer väntan efter fel lösenord och räkningen per
  adress.
- **Lösenord normaliseras inte.** Samma tecken skrivet på två sätt i Unicode ger två lösenord. Det
  kan märkas på en annan dator.
- **Tid mäts inte bort.** Okända namn kostar en signaturkontroll som kända, men ingen mätning visar
  att svarstiden är densamma.
- **Ingen utomstående har granskat detta**, och krypteringen är inte granskad av någon med det som
  yrke. Byggstenarna är kända bibliotek (`ed25519-dalek`, `argon2`, `ring`); hur de är hopsatta är
  vårt eget.
