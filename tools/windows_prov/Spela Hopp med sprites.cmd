@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem exempelsidan Hopp med sprites (modules/hoppsprite) i VyberWeb. Klientens logg
rem hamnar i vy-logg-hopp.txt i samma mapp.
cd /d "%~dp0"
echo VyberWeb öppnas med Hopp med sprites. Stäng fönstret när du har spelat klart.
"%~dp0VyberWeb.exe" "%~dp0hoppsprite.vyp" 2> "%~dp0vy-logg-hopp.txt"
