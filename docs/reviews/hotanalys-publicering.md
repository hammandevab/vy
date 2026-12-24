# Hotanalys: publicera på vyber.se (bygg steg 1)

Skriven av byggagenten. Steg 1 lägger ingen ABI-import till, men det är första gången `vy-serve`
tar emot och serverar något som någon annan än ägaren har gjort, och klienten får en ny väg till
förtroende för en nyckel (SPEC-7.4.9). Planen står i `docs/bygg/README.md`. Testerna som nämns finns
och är gröna.

## Vad

**På servern** (`crates/vy-serve/src/sidor.rs`), på när ägaren sätter `VY_SIDOR_ZONE`:

- Varje konto i sajtens ID-tjänst kan publicera sidor på en egen värd, `<namn>.<zon>`, till
  exempel `vy://ada.sidor.vyber.se/spel`. En sådan värd serverar paketen, deras blobbar,
  användarens signeringsnyckel och zonens delegering av den, och ingenting annat.
- På sajtens egen värd: `/_vy/sidor/open` öppnar en session med ett intyg (som `/_vy/keep/`), och
  med sessionens biljett görs och tas publiceringsnycklar tillbaka, sidor tas bort och kontot
  börjar om. `/_vy/sidor/upload/<sida>` och `unpublish/<sida>` tar en publiceringsnyckel.
- Zonens nyckel (`/data/sidor/zone.key`) signerar delegeringen. Den görs av servern första gången.

**I klienten** (`crates/vy-proto`, SPEC-7.4.9): en värd utan egen `v=vy1`-post får sina nycklar av
zonen en etikett upp, när `_vy.<zon>` har en post `v=vy1; d=<zonens nyckel>` och värden serverar
`/.well-known/vy-delegation` med en rad som zonens nyckel har signerat för just den värden.

**En ny sida**, `publicera` (`modules/publicera`), på sajten: där görs och tas publiceringsnycklarna
tillbaka. **I `vy-dev`**: `publish`, `publish --save-key` och `unpublish`.

Det nya som kommer in i servern: paket på upp till 8 MiB från vem som helst som har en
publiceringsnyckel, och sidor som servern sedan serverar under sitt eget namn. Det nya som går ut:
de sidorna, och en delegering som får nya klienter att lita på en användares nyckel.

## Vem kan missbruka

1. **En användares sida som vill nå sajten**: Arenas rum, ID-tjänsten, det sajten sparar under
   ett konto (`/_vy/keep/`), Brevs relä, webbvisningen, publiceringens eget gränssnitt, eller en
   annan användares lagring och identitet.
2. **Den som har kommit över en publiceringsnyckel**, ur en terminal, en logg, en chatt med en
   assistent eller ett repo.
3. **Den som vill publicera på någon annans värd**: gissa en nyckel, skicka en annan `Host`, ladda
   upp ett paket som är signerat med en annan nyckel.
4. **Den som vill fylla disken eller hålla servern**: många sidor, stora paket, uppladdningar som
   aldrig blir klara, många konton.
5. **Den som tar sig in i servern eller kommer över zonens nyckel.**
6. **Den som styr DNS för en annan zon**, eller vill att en delegering ska gälla där den inte är
   menad: för en annan värd, två nivåer ned, för en värd som har en egen post.
7. **Nätfiske**: en användare som kallar sig något som liknar sajten, eller en sida som i en
   vanlig webbläsare ser ut som sajtens.
8. **Olagligt eller skadligt innehåll** på en användares värd.
9. **Den som läser serverns logg eller disk**, eller användarens terminal.
10. **En släppt klient (före SPEC-7.4.9)** som möter en användares sida.

## Hur begränsas det

1. **En origin per användare.** Allt klienten beslutar om gäller per origin (SPEC-9.5.1), och
   origin är värden. En begäran vars `Host` ligger i zonen besvaras av `sidor.rs` innan något av
   sajtens vägar prövas, och där finns bara `GET` och `HEAD` av paket, blobbar, nyckeln och
   delegeringen; allt annat är 400, 404 eller 405, också zonen själv och namn längre ned. Sajtens egen
   värd serverar ingenting av användarnas. Ett intyg som en användares sida får gäller
   `vy://<namn>.<zon>` (SPEC-G.2.4), och ID-tjänstens `check`, `/_vy/keep/` och `/_vy/sidor/open`
   prövar mot `vy://www.vyber.se`: de vägrar det. En sida kan inte sätta `Host` (SPEC-5.2.7 har inga
   rubriker), så den når sajtens vägar bara genom att begära `net` till sajtens origin, och då
   frågar klienten användaren; där finns ändå bara det som är öppet för vem som helst på nätet.
2. **Två nycklar.** Den första uppladdningen registrerar signeringsnyckeln, och sedan vägrar
   servern varje paket som inte är signerat med den. En publiceringsnyckel ensam kan alltså bara
   ta bort sidor. Att byta signeringsnyckel kräver "Börja om" på `publicera`, alltså användarens
   Vy-ID, och "Börja om" tar samtidigt tillbaka varje publiceringsnyckel, så att en som har läckt
   aldrig hinner registrera en egen; en uppladdning som var på väg prövas mot nyckeln igen innan
   något skrivs. Undantaget är tiden innan den första uppladdningen; `publicera` visar
   signeringsnyckelns id och `vy-dev publish` skriver ut sin, så att de går att jämföra. En nyckel
   tas tillbaka på `publicera`, där också "senast använd" står. Nyckeln skrivs aldrig ut av
   `vy-dev`, visas inte medan den klistras in, sparas läsbar bara för användaren tillsammans med
   den sajt den är för, och skickas aldrig till en annan sajt. Den har formen `vypk_<64 hex>`, så
   att en som hamnat fel går att känna igen.
3. **Värden väljs av kontot bakom nyckeln**, aldrig av något i begäran: uppladdningen går till
   sajtens värd, och servern lägger paketet under kontots nummer. En publiceringsnyckel är 32
   slumpade byte, och servern har bara dess SHA-256; nyckeln prövas innan något mer av kroppen
   läses. `Host` väljer bara vad som serveras, och den som skickar en annan `Host` får se det som
   redan är publikt. `X-Forwarded-Host` tros bara bakom en proxy (`--behind-proxy`).
4. **Gränser.** 8 MiB per paket och 32 MiB uppackat (nollor packas tiotusen gånger), 20 sidor och 32 MiB per konto, 30 uppladdningar i timmen och en
   åt gången per konto, fem publiceringsnycklar, 2 GiB för hela zonen och 512 MiB fritt på
   volymen (sedan 507). En uppladdning utan uppgiven längd, med för lång längd, med `Connection:
   upgrade` eller på en användares värd vägras oläst. Huvudet (versionen och de två nycklarna)
   ska komma inom 10 sekunder; högst 16 huvuden är på väg åt gången, två från en adress. En
   anslutning utan nyckel håller alltså ingen av de fyra platser där paket läses. Huvudet prövas
   först (nycklarna, kontots tur och timme, och om paketets längd får plats hos kontot, i zonen
   och på volymen), och sedan läses resten i en egen tråd, aldrig av serverns fyra arbetstrådar,
   högst 120 s och högst 30 s utan data. Konton görs i ID-tjänstens takt (tio om dygnet från en
   adress). Det som återstår: `tiny_http` tar en ny anslutning i en ny tråd bara när ingen tråd är
   ledig, så en skur av tysta anslutningar kan få andra att vänta, högst så länge huvudets tid är.
5. **Den som besökt sidan har nyckeln pinnad.** Med zonens nyckel kan en inkräktare gå i god för
   en egen nyckel för en användares värd, men bara nya besökare tror på den, och bara om
   inkräktaren också kan servera på värden; en klient med pinnad nyckel ser begränsat läge
   (SPEC-7.4.4). Zonens nyckel ligger läsbar bara för servern på volymen, som ID-tjänstens. Byts
   den, byts TXT-posten, och gamla delegeringar håller inte längre. **Det som saknas:** en
   nyckellogg för användarnas värdar (SPEC-7.6), som skulle göra en utbytt nyckel synlig i
   efterhand.
6. **Delegeringen är smal.** Den gäller bara när värden saknar egen post, bara från
   `_vy.<namnet en etikett upp>`, bara med uttryckliga `d=`-poster, bara för den värd som står i
   den signerade raden, och bara för nycklar som värden också serverar. Zonens ägare kan redan
   sätta varje värds TXT-post; delegeringen ger ingen mer makt än så. En zon som delegerar men inte
   håller ger begränsat läge utan fråga; ett misslyckat uppslag av zonen ger SPEC-7.4.8:s `net`
   efter fråga och inget annat.
7. **Namn och HTML.** Namnen `www`, `id`, `api`, `mail`, `vy`, `vyber`, `sidor`, `admin`,
   `static`, `cdn` och `webb` kan inte publicera (ID-tjänsten tar redan inte `admin` och `vy`),
   och inte heller ett namn vars värd skulle börja med `xn--` (som en webbläsare kan visa som
   andra bokstäver), ha `--` på plats 3–4 eller sluta med `-`.
   Klientens adressfält visar hela värden. För en vanlig webbläsare serverar en användares värd
   en fast sida utan skript (`default-src 'none'`) som säger "Publicerad av <namn> på <värd>.
   Webbplatsen har inte granskat sidan.", med sidans namn, sammanfattning och textreserv, allt
   escapat. Ingen webbvisning på användares värdar. En webbläsare räknar ändå
   `ada.sidor.vyber.se` och `www.vyber.se` som samma sajt; sajten sätter inga kakor och användaren
   kan inte lägga något skript där, så det ger inget att nå i dag. En egen domän är öppen fråga 1 i
   planen.
8. **Spärr**, som ägaren har beslutat. `VY_SIDOR_BLOCKED` spärrar konton: deras värd svarar 410
   på allt, och de kan varken ladda upp, ta bort sidor, göra eller ta tillbaka nycklar eller börja
   om. Filerna ligger kvar; tar ett spärrat konto bort sig självt ligger sidorna kvar, dolda (410),
   tills ägaren tar bort dem med `VY_SIDOR_REMOVE` eller häver spärren. En användares sida körs i
   klientens sandlåda som varje annan sida.
9. **Loggen** får aldrig en kropp, en nyckel eller en biljett: bara metod, väg, status och
   längd. På disken står publiceringsnycklarnas SHA-256, signeringsnyckelns publika halva, kontots
   namn, paketen och deras index. En lista av sidorna eller en blob som inte finns besvaras ur
   indexen, utan att något paket packas upp.
10. **Släppta klienter** ser en användares sida som en vars utgivare inte är bekräftad
    (SPEC-7.4.7): `net` till sidans egen värd, `identity` och `messaging` efter fråga, ingen
    lagring och ingen pinnad nyckel. På sidans egen värd finns ingen server att nå.

## Test som bevisar begränsningen

| Hot | Test |
| --- | --- |
| 1 | `sidor_tests::a_users_host_reaches_nothing_of_the_site`: varje väg sajten har, på en användares värd, i zonen själv och ett namn längre ned; sajtens värd serverar inget av användarens. `tests/sidor.rs`: `a_published_page_is_trusted_through_the_zone` (sidans origin är inte sajtens, och sajten får ingen pinnad nyckel) |
| 2 | `sidor_tests::the_publishing_key_and_the_signing_key_are_both_needed`: en annan signeringsnyckel, ett manifest signerat med en annan än den som skickas, en annan användares nyckel, en nyckel som tagits tillbaka, "Börja om"; `starting_over_takes_back_every_publishing_key`: en gammal nyckel efter "Börja om", och en uppladdning på väg när kontot börjar om |
| 3 | samma; `an_upload_over_a_socket`: en okänd nyckel vägras efter huvudet; `an_account_is_kept_and_a_deleted_one_takes_its_pages`: nyckeln står inte i någon fil |
| 4 | `an_account_is_held_to_its_limits` (namn, sidor, timmen, nycklar, zonens tak, en kropp som tar slut); `an_upload_over_a_socket` (för lång, utan längd, på en användares värd: oläst); `the_head_is_tried_before_the_package_is_read` (signeringsnyckeln, sidorna, zonen och volymen, utan att paketet läses); `quiet_connections_hold_no_upload` (sex tysta anslutningar, en sjunde från samma adress, en riktig uppladdning bredvid, 408 när huvudet inte kommer; `X-Forwarded-Host` bara bakom en proxy); `a_missing_blob_and_the_list_unpack_nothing` |
| 5, 6 | `spec_7_4_9_*` i `vy-proto` (`delegation_tests.rs`) och `vy-manifest` (`delegation.rs`): delegeringen håller bara för sin värd och zonens nyckel, en nivå ned, inte för en värd med egen post, och en som inte håller ger begränsat läge utan fråga |
| 7, 8 | `a_user_publishes_on_a_host_of_their_own` (HTML utan skript, med CSP och vem som publicerat); `the_site_blocks_an_account_and_reserves_names`; `a_name_that_would_be_no_plain_host_cannot_publish`; `a_blocked_account_keeps_its_pages_hidden_until_the_owner_decides` |
| 9 | `vy-dev`: `the_publishing_key_is_kept_for_the_user_alone` (läsbar bara för användaren, bara för sin sajt, och det som inte är en nyckel sparas inte) |
| 10 | `tests/sidor.rs`: `without_the_zones_record_the_page_is_unconfirmed` |
| `publicera` | `modules/publicera/src/tests.rs`: sidan frågar bara sin egen origin, först om sajten tar emot sidor, nyckeln visas en gång och kopieras under kopieringsgesten, en session som gått ut börjar om, och "Börja om" säger vad det kostar |

## Öppet

- En nyckellogg för användarnas värdar (punkt 5).
- En skur av tysta anslutningar kan få andra att vänta i `tiny_http`, högst så länge huvudets tid
  är (punkt 4).
- Egen domän eller Public Suffix List för zonen, innan användares HTML eller webbvisning kommer
  till deras värdar (punkt 7).
