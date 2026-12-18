# Granskning 0130 – vy-shell: VyberWebs egen ID-tjänst i inloggningen

Granskat: `5212ff0` på grenen `id-standard`, ett commit ovanpå `origin/main`. Jag skrev inte koden
och har inte ändrat i den.

**Dom.** Slå ihop efter fynd 1, två rader text i `docs/identitet/README.md`. Standardvalet
försvagar inte det som granskning 0069, fynd 4, skyddar: ingen sida kan välja vart en inloggning
går. Det som finns kvar är en liten risk av ett annat slag, med en enda mottagare (fynd 2).

**Vad ändrades.** Utan vald ID-tjänst står nu `www.vyber.se` i inloggningens fält i stället för
ingenting. `VY_ID_SERVICE` och tjänsten från förra inloggningen (`id-service.txt`) går före som
förut; ett tomt eller ogiltigt namn ger standardvalet. Bara i fönstret: utan fönster är fältet tomt
som förut. `Instruktioner.txt` säger att Brev går att öppna från startsidan.

**Spec-id som berörs.** Inga. `SPEC.md`, `docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.
Ingen mening säger vad fältet fylls med: SPEC-11.3.8 och SPEC-G.2.5 säger var inloggningen står och
öppnas, SPEC-9.5.5 var identiteten sparas. Bilaga G förbjuder inget standardval. SPEC-9.5.6 gör det
snarare nyttigt: Brev godtar bara konton från användarens egen tjänst.

**Risk.** Den som har konto hos en annan tjänst och inget sparat val kan skriva sitt lösenord mot
`www.vyber.se` utan att titta (fynd 2).

**Bevis.**

- `cargo fmt --all --check` och `cargo clippy -p vy-shell --all-targets -- -D warnings`: rent.
- `cargo test -p vy-shell --lib`: 131 gröna, 2 ignorerade sedan förut, med det nya
  `the_login_form_names_vyberwebs_own_service_when_none_is_chosen`. Modulerna testerna läser tog
  jag från en annan arbetskopia där deras källkod är densamma.
- `cargo test -p vy-cli --lib review_0069`: 14 av 14. Testerna som läser provbyggets filer
  (`review_0091`, `0113`, `0114`, `0115`): gröna.
- `python3 tools/spec_trace.py`: 298 av 298.
- Inte kört: hela `cargo test --workspace`, modul-, konformans- och prestandagrinden.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad mot sidor. Ny men liten: en fast tjänst som klienten själv föreslår.

## Fynd

**1 (måste före merge, liten). `docs/identitet/README.md` säger motsatsen.**

- Rad 60–61: "ID-tjänsten som står ifylld är den du själv valde förra gången … Första gången är
  fältet tomt." Nu står `www.vyber.se` där första gången. CLAUDE.md pekar på det dokumentet för
  läget.
- Det är dokumentet som ska rättas, inget `spec:`-commit: specen säger inget om fältet. Förslag:
  "… den du själv valde förra gången, annars VyberWebs egen, `www.vyber.se`. Aldrig en som sidan
  du tittar på väljer."
- Samma sak står i tre startfiler ("klienten fyller bara i en tjänst som användaren har valt":
  `Prova Vy-ID.cmd`, `Spela Arena via servern.cmd`, `Spela Tassar via servern.cmd`) och i
  kommentaren till `open_login` ("with no other"). Rätta gärna samtidigt (startfilerna är CRLF).

**2 (inte blockerande). Det som är kvar av risken i 0069:4.**

- 0069:4: vilken sida som helst blev mottagare av en inloggning, valde salt och kostnad och fick en
  signatur gjord med nyckeln från lösenordet. Nog för att pröva lösenord i lugn och ro.
- Standardvalet är inte samma sak. Det är ett namn i klienten, lika för alla sidor. Fältet fylls
  bara från `VY_ID_SERVICE`, från `id-service.txt` i klientens datakatalog (en sidas lagring ligger
  under `storage/` och når inte filen), från en inloggning som gick igenom eller från det
  användaren själv skrev. En sida kan inte påverka det.
- Ingen inloggning utan användarens tryck. Plånboken kontaktar tjänsten i fältet bara efter
  "Logga in", "Skapa konto" eller Enter i rutan; annars bara identitetens egen tjänst, för ett nytt
  certifikat. Att rutan öppnas, också från en sidas fråga, skickar ingenting.
- Rutan säger vart det går: första raden är "Vy-ID hos" och fältet, ovanför namn och lösenord.
  Men markören står i "Namn" när fältet är ifyllt, så det är lätt att skriva förbi det.
- Kvar: den som har sitt konto någon annanstans och saknar sparat val (ny dator, ny mapp) ger
  `www.vyber.se` samma material som 0069:4 gav sidan. Mottagaren är en, ägarens egen server, som
  redan har sina egna konton låsta under lösenorden. I dag finns ingen annan tjänst än provets
  lokala. Ett rimligt pris för att Brev ska fungera från startsidan.

**3 (inte blockerande). Testet från 0069 prövar inte fönstrets väg.**

- `review_0069_the_login_form_names_no_service_the_user_did_not_choose` körs utan fönster, där
  fältet är tomt. Det håller fortfarande det viktiga, att rutan aldrig tar sidans värd:
  `open_login` är samma kod med och utan fönster. Men namnet stämmer inte längre i fönstret.
- Det nya testet prövar `chosen_service`, som inte får någon sida in, och att startsidans Brev
  leder dit. De fyra raderna i `Shell::new` som läser variabeln och filen har jag bara läst.
- Det räcker. Förslag när någon rör testet: kör det också med `DEFAULT_ID_SERVICE` ifylld och kräv
  att inloggningen bara når `www.vyber.se`, aldrig `spel.example`.

**4 (inte blockerande). Ett sparat val går före, också ett gammalt.**

- Ordningen håller: `VY_ID_SERVICE`, sedan `id-service.txt`, sedan standardvalet. En tom fil ger nu
  `www.vyber.se` i stället för tomt. Filen skrivs bara efter en lyckad inloggning, så tom blir den
  bara om någon har ändrat den. Ingen överraskning.
- Men `Prova Vy-ID.cmd` har ingen egen mapp. Den som har loggat in där har `127.0.0.1:<port>`
  sparat i vanliga VyberWebs mapp och ser det i rutan, inte `www.vyber.se`; är den fortfarande
  inloggad är det hos den lokala tjänsten, och Brev godtar då inga konton från `www.vyber.se`
  (SPEC-9.5.6). Meningen i `Instruktioner.txt` stämmer inte för just den. Förslag: "Har du provat
  Vy-ID: logga ut och skriv `www.vyber.se`."
- Ett `VY_ID_SERVICE` som är satt men tomt eller ogiltigt ger nu `www.vyber.se` och hoppar över den
  sparade filen. Ingen startfil gör så.

**Rekommendation.** Merge efter fynd 1. Fynd 2–4 kan vänta.

## Efter rättningen

Granskat: `b3e71a7`, ett commit till på grenen. Bara text: dokumentet, `Instruktioner.txt`, tre
startfiler och en kommentar i `shell.rs`.

- **Fynd 1 är rättat.** `docs/identitet/README.md` säger nu att fältet har ditt förra val, annars
  `www.vyber.se`, att tjänsten står först i rutan och att du kan skriva en annan. Det stämmer med
  koden. Startfilerna och `open_login` säger "annars VyberWebs egen". Startfilerna är fortfarande
  CRLF på varje rad.
- **Fynd 4:s förslag är gjort.** `Instruktioner.txt` säger vad den gör som har provat
  `Prova Vy-ID.cmd`. Knappen heter "Vy-ID: …" i klienten, så "knappen Vy-ID" går att hitta.
- **Två småsaker i orden, inte blockerande.** "Aldrig sajten du råkar titta på" är sant som "aldrig
  tagen från sajten", men på `vy://www.vyber.se/brev` är det just den sajten som står där. "Aldrig
  en som sajten väljer" vore exaktare. I `Prova Vy-ID.cmd` är kommentaren ombruten mitt i en
  mening ("Efter en" ensamt på slutet av raden).
- **Fynd 2 och 3 står kvar** som de var, och ingen av dem är blockerande.
- **Grindarna.** `cargo fmt --all --check` och `cargo clippy -p vy-shell --all-targets -- -D warnings`
  är rena. Testerna som läser startfilerna (`review_0091`, `0113`, `0114`, `0115`) är gröna, och
  `tools/spec_trace.py` ger 298 av 298. De frysta filerna är orörda. Jag körde inte om
  `vy-shell`s tester, eftersom bara en kommentar har ändrats där.

**Rekommendation.** Merge.
