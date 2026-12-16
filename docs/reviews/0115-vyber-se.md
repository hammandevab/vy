# Granskning 0115 – provbygget och dokumenten: sajten på www.vyber.se

Granskat: `7b48f8d` på grenen `vyber-se` (diffen mot `5a667fa`) och anteckningen
`docs/notes/vyber-se.md`, mot `vy-serve`, `vy-id`, `Dockerfile`, `railway.toml`,
`tools/publish_site.sh` och policyn i `vy-manifest`. Jag skrev inte koden. Mina tester ligger i
`crates/vy-cli/tests/review_0115.rs`. Fem är gröna. Fem är ignorerade och visar fynd 1–5. Var och
en av de fem blev grön när jag provade att rätta fyndet på en kopia (sedan återställd).

**Dom.** Slå ihop när fynd 2–4 är rättade. Alla tre gäller text i anteckningen, ungefär tio rader.
Fynd 1 och 5 kan följa med. Startfilerna stämmer. Det anteckningen säger om kontona och om
Railways namn stämmer med koden.

**Vad ändrades.** De fyra startfilerna som hämtar från servern öppnar `vy://www.vyber.se/…` och
fyller i samma värd som ID-tjänst. Frågan om att kontakta servern beskrivs nu med villkor
("Frågar VyberWeb …", "Saknar adressen nyckel i DNS …"). `MAC.md`, `EXEMPEL.md` (Tassar),
`brev/README.md` och `railway.toml` har det nya namnet. Ingen kod ändrades.

**Spec-id som berörs.** Ingen mening ändrad. Det som beskrivs hör till SPEC-7.4.5, SPEC-7.4.7,
SPEC-8.2.3 och SPEC-J.2.1. `spec_trace.py` ger 267 av 267.

**Risk.** Allt som hänger på det gamla namnet slutar gälla när Railway startar om med
variablerna. Det gäller provbygget som ligger ute nu, inloggningarna och Brevs enheter. Det är
väntat, men inte allt står i anteckningen (fynd 2). En TXT-post som inte stämmer stänger Arena och
Brev ute från servern, och klienten frågar inte först (fynd 4).

**Bevis** (felsökningsbygge, Linux). `review_0113` har 4 gröna och 1 ignorerad sedan förut.
`review_0114` har 8 gröna. Mina gröna tester:

- Fråga 1. Alla fyra startfiler som når servern öppnar `www.vyber.se` och har samma värd i
  `VY_ID_SERVICE`. Ingen startfil, workflow, serverfil eller text i `docs/` utanför `notes/` och
  `reviews/` nämner Railways namn. Fynd 1 gäller texter som säger "den publika Railway-adressen"
  utan att nämna namnet.
- Fråga 2 och 4. Jag startade sajten om med det nya namnet på samma katalog, som Railway gör.
  Kontot och tjänstens nyckel finns kvar. Samma namn och lösenord ger samma kontonummer, och
  Arenas sparade inställningar på servern ligger under det numret. En inloggning mot det gamla
  namnet nekas, och `check` tar inte en identitet från före bytet. Brevs enhet från före bytet läses
  inte, men dess katalog ligger kvar.
- Fråga 3. När posten finns ger policyn `net` till sidans egen server utan fråga. Saknas posten
  frågar klienten. `identity` och `messaging` frågas i båda fallen. Texterna med villkor stämmer
  alltså med och utan posten. En sida som hämtas från Railways namn och är signerad för
  `www.vyber.se` får inget `net` och ingen fråga.
- Fråga 5. `VY_SITE_ORIGIN` läses bara av bygget, som `ARG` i Dockerfile. `VY_HOST_NAME` läses av
  servern när den startar.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Med posten kör klienterna sidorna i fullt läge
och pinnar nyckeln (fynd 4).

## Ordningen (fråga 5)

1. Sätt båda variablerna och låt Railway **bygga** om. En omstart utan bygge ger länkarna och
   ID-tjänsten det nya namnet, men sidorna är fortfarande signerade för Railways namn. Då når de
   inte servern från `www.vyber.se`.
2. Från den omstarten når provbygget som ligger ute nu inte servern. Det är byggt från main, som
   har Railways namn. Arena och Brev får inget nät, och inloggningen nekas. Kontrollera att
   `https://www.vyber.se/.well-known/vy-id` säger `vy-id1 www.vyber.se` och att
   `/_vy/room/arena` säger `https://www.vyber.se`. Slå sedan direkt ihop `vyberweb` och
   `vyber-se` med main, så att ett nytt provbygge läggs ut. Main har ingen av grenarna i dag.
3. Lägg TXT-posten med raden som `https://www.vyber.se/.well-known/vy-dns` visar efter
   omstarten. Den kan komma före eller efter, men den måste stämma (fynd 4).
4. Logga ut i VyberWeb och logga in igen hos `www.vyber.se`.

## Fynd

1. **Lågt – tre texter kallar Railways adress den publika.** `README.md` rad 30,
   `docs/multiplayer/README.md` i "Det viktigaste att veta först" och `docs/EXEMPEL.md` rad
   1313–1314 (Arena) kallar fortfarande Railways adress "den publika" och säger att Vy frågar
   först där.
   Multiplayer-texten tar dessutom upp en egen domän som en väg som ännu inte är vald. Från
   Railways adress når Arena nu inte sin server. Avsnittet ingår inte i `BYGGHANDBOK.md`.
   (`..._no_document_calls_railways_address_the_public_one`)
2. **Medel – anteckningen säger inte vad som stannar hos det gamla namnet.** Reläet läser vid start
   bara de enheter vars certifikat har det namn tjänsten nu signerar som. Brev som väntar i de
   gamla köerna levereras därför aldrig, och katalogerna rensas aldrig från volymen. Varje person
   måste logga ut, logga in och trycka "Anslut till Brev" igen. Arenas inställningar på kontot kommer
   tillbaka efter en ny inloggning. Det klienten har sparat lokalt gäller däremot per origin och
   stannar hos Railways namn. Den som spelar utan Vy-ID börjar alltså med standardinställningar och
   standardtangenter. (`..._the_note_says_what_stays_behind_with_the_old_name`)
3. **Medel – raden om `VY_SITE_ORIGIN`.** Raden säger att Arena, Tassar och Brev når sin server
   tack vare variabeln. Tassar har ingen server och begär ingen capability. Bara Arena och Brev har
   det origin-block som `vy-publish build --origin` fyller i. Raden säger inte heller att
   variabeln hör till bygget och bara verkar efter ett nytt bygge.
   (`..._the_note_says_which_pages_the_origin_is_for`)
4. **Medel – posten pinnar nyckeln.** Anteckningen säger bara att posten skulle "sluta stämma"
   utan `VY_KEY`. Med posten pinnar varje klient nyckeln vid sitt första besök (SPEC-7.4.5). Byts
   nyckeln sedan körs sidorna i begränsat läge, och klienten frågar inte först: SPEC-7.4.7 gäller
   inte en origin med pinnad nyckel. Arena och Brev når då inte servern förrän nyckeln roteras med
   `next_key_id` (SPEC-7.4.4). Samma sak händer redan vid första besöket om posten inte stämmer med
   `/.well-known/vy-key` eller inte går att läsa (`DnsMismatch`, `DnsUnreadable`). Under Railways
   namn gav en ny nyckel bara en ny fråga. Skriv detta i anteckningen och hänvisa till `vy-dns`.
   (`..._the_note_says_that_the_key_is_pinned`)
5. **Lågt – en annan granskares test ändrat.** Commiten bytte värden i
   `review_0114_the_brev_question_is_whole_for_the_names_it_was_whole_for` från Railways namn (33
   tecken) till `www.vyber.se` (12 tecken). Testet håller med båda namnen
   (`..._the_brev_question_is_whole_for_both_names`). Bytet behövdes alltså inte och gjorde testet
   svagare. Ändra tillbaka, eller pröva båda namnen.
   (`..._review_0114s_test_asks_with_the_longer_name`)

**Rekommendation.** Slå ihop efter fynd 2–4. Följ ordningen ovan när Railway startas om.

## Efter granskningen

Författaren rättade alla fem fynden i commitet efter den här sidan, och alla fem testerna är gröna.

1. **Fynd 1.** README, `docs/multiplayer/README.md` och EXEMPEL säger att den publika servern ligger på `www.vyber.se`. Frågan gäller en adress utan nyckel i DNS, som Railways eget namn.
2. **Fynd 2.** Anteckningen säger att Brevs enheter och köer och Arenas inställningar i klienten stannar hos det gamla namnet.
3. **Fynd 3.** Raden om `VY_SITE_ORIGIN` nämner Arena och Brev, och säger att variabeln gäller från nästa bygge.
4. **Fynd 4.** Anteckningen säger att klienten pinnar nyckeln, att posten måste stämma exakt (`/.well-known/vy-dns`) och att posten byts samtidigt som `VY_KEY`.
5. **Fynd 5.** Testet i granskning 0114 frågar åter med Railways långa namn.

Ordningen för ägaren står i koordinatorns meddelande till honom vid sammanslagningen.
