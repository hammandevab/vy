# Granskning 0114 – vy-shell, provbygget: klienten heter VyberWeb

Granskat: `0aa0241` på grenen `vyberweb` (diffen mot `ce02dff`) och anteckningen
`docs/notes/vyberweb.md`. Jag skrev inte koden. Mina tester ligger i `crates/vy-cli/tests/review_0114.rs`:
tre är gröna, fem är ignorerade och visar fynd 1–5. Var och en av de fem blev grön när jag provade
att rätta fyndet på en kopia (sedan återställd).

**Dom.** Slå ihop när fynd 1 och 2 är rättade; båda gäller bara text, ungefär åtta rader.
Fynd 1 fäller Windows-provbygget på main, så ingen ny zip läggs ut. Fynd 3–5 kan följa med i samma
commit eller senare. Fynd 4 är ägarens val.

**Vad ändrades.** Det användaren ser i klienten säger VyberWeb: fönstrets titel, den tomma fliken,
frågan om Brev, felvyn för en sida som kräver en nyare klient, devtools och skärmläsarens namn.
Windows-provbygget har `VyberWeb.exe` i mappen `VyberWeb`, och zip-filen läggs upp under det nya
och det gamla namnet. Craten, loggraderna (`vy-shell:`), release-zipparna och datamappen (`%APPDATA%\vy`)
är oförändrade.

**Spec-id som berörs.** Ingen mening ändrad. Texterna hör till SPEC-11.3.11 (frågan om Brev) och
SPEC-4.3.3 (en sida för en nyare klient). `spec_trace.py` ger 267 av 267. `SPEC.md`,
`docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.

**Risk.** Att vännernas provbygge slutar uppdateras (fynd 1). Inloggning, svar på frågor och
pinnade nycklar följer med till den nya mappen, eftersom datamappen inte bytt namn.

**Bevis** (felsökningsbygge, Linux; Windows-jobbet körs bara på main och har inte körts för grenen).

- `vy-cli`: `release` 9 gröna, `review_0091` 5 gröna (publiceringen med en falsk `gh`),
  `review_0113` 4 gröna och 1 ignorerad sedan förut, `brev_shell_tests::spec_j_2_1_*` grön.
- `vy-shell`: de ändrade testerna (devtools, SPEC-4.3.3, frågan om Brev, `a11y`, `page`) och
  `the_windows_test_build_looks_for_lines_the_client_prints` gröna.
- Mina gröna: bygget och publiceringen säger samma namn, och ingen release, fil eller tagg tas bort.
  Den första publiceringen, när förhandsversionen inte finns, gör den med båda zip-filerna (samma
  byte). Loggraderna börjar med `vy-shell:` som förut. Författaren ändrade namnen i
  `review_0091.rs`, `review_0113.rs` och `release.rs`. Kontrollerna är lika starka som förut.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Fynd

1. **Hög – Windows-provbygget fäller sig självt.** Stegen "What the .cmd says for each log" och
   "What the Hopp 3D .cmd says for each log" letar efter `'Vy skrev ingenting'`, men startfilerna
   skriver nu "VyberWeb skrev ingenting". Fallet med tom logg fäller steget, och då fäller det också
   jobbet `prov` innan mappen sparas. Därför körs aldrig `publicera`, och vännerna får inget nytt
   bygge. Rättning: byt de två raderna i `windows-prov.yml`. (`..._what_the_start_file_says`)
2. **Medel – texter som missades.** På fem rader i `Instruktioner.txt` står fortfarande "Vys":
   rad 191 ("Vys rader"), rad 286–287 ("Vys egen rad ... inte Vys"), rad 289 ("Vys övre del") och
   rad 314 ("Vys egen yta"). Samma sak gäller rad 20 i `Prova Vy-ID.cmd`. Raderna säger vilken del
   av fönstret som är programmets och var ett lösenord får skrivas. Där bör samma namn stå som i
   titelraden. Strecket under rubriken på rad 1 är 26 tecken långt, men rubriken är 32.
   I `crates/vy-shell` missades inget: där betyder "Vy" formatet ("Inte en Vy-sida", Vy-ID) eller
   står i testernas sidor. (`..._the_folder_says_vyberweb_...`)
3. **Lågt – felrubriken bryts.** I ett fönster smalare än ungefär 609 px bryts "Sidan kräver en nyare
   version av VyberWeb" i två rader (minsta fönstret är 480 px). Andra raden hamnar då 15 px ner i
   detaljtexten. De sex andra rubrikerna får plats på en rad vid 480 px. "Sidan kräver en nyare
   version" ryms (373 av 416 px). (`..._every_error_title_has_one_line_...`)
4. **Lågt – frågan om Brev är 46 px längre.** Reservformuleringarna fungerar: varje bredd visar en
   hel formulering. Med den publika servern i ett fönster av startstorleken (1024 px) ryms nu hela
   meningen, med "sajten ser bara förseglade brev", bara för namn på upp till 6 tecken. Förut rymdes
   namn på upp till 12. Meningen om nycklarna (SPEC-11.3.11) faller bort under 568–693 px, beroende
   på namnets längd. Förut var gränsen 521–646 px. Ägaren väljer: behåll texten eller korta den.
   (`..._the_brev_question_is_whole_...`)
5. **Lågt – anteckningen stämmer inte helt.**
   - "Namnet på flikprocessernas skrivbord" är i själva verket visningsnamnet på en
     AppContainer-profil. Profilen görs bara med `VY_SANDBOX=strict` och bara en gång, så en dator
     som redan har den behåller "Vy tab process".
   - "Ingen normativ mening i specen namnger klienten" stämmer inte: SPEC-11.3.5, -11.3.6, -11.3.8,
     -11.3.9, -11.3.10 och -11.3.11 säger "Vy:s fönster". Meningarna ligger utanför det frysta. Att
     byta namnet där kräver ett `spec:`-commit, och det beslutet är ägarens.
   - Påståendet att Instruktioner.txt säger VyberWeb där den menar programmet stämmer inte, se
     fynd 2.
   - Värt att nämna under "Inte ändrat än": `Vy.app` på macOS (`CFBundleName` "Vy", så menyraden och
     Dock säger Vy) och hjälptexten `usage: vy-shell`. (`..._the_note_is_true`)

Utanför commiten: sidorna Arena och Brev säger själva "Vy frågar", "en nyare Vy" och
"Vy-klienten". En sida är skriven för alla Vy-klienter, och en ändring där kräver nya guldbilder.

**Rekommendation.** Merge efter fynd 1 och 2.

## Efter granskningen

Författaren rättade alla fem fynden i commitet efter den här sidan, och alla fem testerna är gröna.

1. **Fynd 1.** Arbetsflödet letar efter "VyberWeb skrev ingenting".
2. **Fynd 2.** `Instruktioner.txt` och "Prova Vy-ID.cmd" säger "VyberWebs" i stället för "Vys", och rubriken är understruken i sin längd.
3. **Fynd 3.** Rubriken heter nu "Sidan kräver en nyare version". Texten under den säger VyberWeb.
4. **Fynd 4.** Ägarens ombud valde det korta: frågan säger "Nycklarna stannar här". Den ryms då för lika långa namn som när den sa "i Vy".
5. **Fynd 5.** Anteckningen är rättad:
   - AppContainer-profilen nämns i stället för ett skrivbord.
   - De sex meningarna i specen nämns.
   - `Vy.app` och sidornas egna texter står kvar som inte ändrat.

