@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem exempelsidan Arena (modules/arena) från den publika servern, där rummen
rem finns. Adressen har ingen nyckel i DNS, så VyberWeb frågar först om sidan får
rem kontakta sin egen server (SPEC-7.4.7): svara Tillåt. Svaret sparas, så
rem frågan kommer bara första gången. Klientens logg hamnar i
rem vy-logg-arena-servern.txt i samma mapp.
cd /d "%~dp0"
echo VyberWeb öppnas med Arena från servern på internet.
echo.
echo VyberWeb frågar först om sidan får kontakta sin egen server: svara Tillåt.
echo.
echo   Startmenyn: välj spel och tryck Spela nu (eller Enter).
echo   Eget rum: skriv en kod och ge den till den du vill spela med.
echo   Musen låses när du kommer in. Escape släpper den och visar pausmenyn.
echo   Gå:      W A S D          Smyg: Skift
echo   Spurta:  V, eller W två gånger snabbt   Glid: Ctrl två gånger snabbt
echo   Hoppa:   mellanslag (mot en kant: klättra upp)   Ducka: Ctrl
echo   Skjut:   vänster musknapp   Sikte: höger   Ladda: R
echo   Vapen:   1 2 3   Granater: 4 5 6 7   Förra vapnet: Q
echo   Granska vapnet: F   Släpp: G   Ta upp, cykla: E
echo   Barrikad: håll E vid en plats i början av rundan
echo   Fraktionens förmåga: X
echo   Köp:     B                Ställning: Tab
echo   Tangenter, mus, ljud och musik ställs in i menyn.
echo   Ljud:    hörs när du har klickat i fönstret. Ctrl+M tystar.
echo.
echo Den som öppnar Arena från samma adress samtidigt hamnar i samma rum.
rem Servern är också ID-tjänst. Arena sparar inställningar och tangenter på
rem kontot när sajten är ID-tjänst (docs/identitet/README.md, "Det en sida
rem sparar"), och klienten fyller bara i en tjänst som användaren har valt:
rem här väljer filen servern åt dig. Variabeln fyller bara i formuläret för
rem att logga in; den som redan är inloggad hos en annan tjänst förblir det.
set "VY_ID_SERVICE=vy-production-d83b.up.railway.app"
"%~dp0VyberWeb.exe" "vy://vy-production-d83b.up.railway.app/arena" 2> "%~dp0vy-logg-arena-servern.txt"
