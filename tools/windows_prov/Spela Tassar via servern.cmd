@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem exempelsidan Tassar (modules/tassar) från den publika servern i stället
rem för ur mappen, så som en Vy-sida hämtas: över HTTPS, som ett signerat
rem paket. Sidan ligger på servern sedan den 4 december 2026
rem (docs/notes/tassar-pa-servern.md). Klientens logg hamnar i
rem vy-logg-tassar-servern.txt i samma mapp.
cd /d "%~dp0"
echo VyberWeb öppnas med Tassar, hämtad från servern. Det kräver internet.
echo.
echo   Kex:      W A S D och mellanslag
echo   Lakrits:  piltangenterna och höger Ctrl
echo.
echo Stäng fönstret när ni har spelat klart.
rem Servern är också ID-tjänst. En sida på den kan spara på kontot, som
rem Arena sparar inställningar och tangenter (docs/identitet/README.md, "Det
rem en sida sparar"), och klienten fyller bara i en tjänst användaren valt:
rem här väljer filen servern åt dig. Variabeln fyller bara i formuläret för
rem att logga in; den som redan är inloggad hos en annan tjänst förblir det.
set "VY_ID_SERVICE=vy-production-d83b.up.railway.app"
"%~dp0VyberWeb.exe" "vy://vy-production-d83b.up.railway.app/tassar" 2> "%~dp0vy-logg-tassar-servern.txt"
