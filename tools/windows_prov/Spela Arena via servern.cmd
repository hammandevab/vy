@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem exempelsidan Arena (modules/arena) från den publika servern, där rummen
rem finns. Adressen har ingen nyckel i DNS, så Vy frågar först om sidan får
rem kontakta sin egen server (SPEC-7.4.7): svara Tillåt. Svaret sparas, så
rem frågan kommer bara första gången. Klientens logg hamnar i
rem vy-logg-arena-servern.txt i samma mapp.
cd /d "%~dp0"
echo Vy öppnas med Arena från servern på internet.
echo.
echo Vy frågar först om sidan får kontakta sin egen server: svara Tillåt.
echo.
echo   Startmenyn: välj spel och tryck Spela nu (eller Enter).
echo   Eget rum: skriv en kod och ge den till den du vill spela med.
echo   Musen låses när du kommer in. Escape släpper den och visar pausmenyn.
echo   Gå:      W A S D          Smyg: Skift
echo   Hoppa:   mellanslag       Ducka: Ctrl
echo   Skjut:   vänster musknapp   Sikte: höger   Ladda: R
echo   Granater: 4 5 6 tar fram, vänster musknapp kastar
echo   Köp:     B                Ställning: Tab
echo   Musens känslighet, ljudstyrka och omvänd mus: i menyn
echo   Arena på servern har inget ljud än: det finns i "Spela Arena.cmd".
echo.
echo Den som öppnar Arena från samma adress samtidigt hamnar i samma rum.
"%~dp0vy-shell.exe" "vy://vy-production-d83b.up.railway.app/arena" 2> "%~dp0vy-logg-arena-servern.txt"
