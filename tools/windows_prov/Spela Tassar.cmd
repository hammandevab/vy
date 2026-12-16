@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem exempelsidan Tassar (modules/tassar) i VyberWeb, ett spel för två vid samma
rem tangentbord. Klientens logg hamnar i vy-logg-tassar.txt i samma mapp.
cd /d "%~dp0"
echo VyberWeb öppnas med Tassar, ett spel för två vid samma tangentbord.
echo.
echo   Kex:      W A S D och mellanslag
echo   Lakrits:  piltangenterna och höger Ctrl
echo.
echo Stäng fönstret när ni har spelat klart.
"%~dp0VyberWeb.exe" "%~dp0tassar.vyp" 2> "%~dp0vy-logg-tassar.txt"
