@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem referenssidan sprites i Vy, sparar klientens logg bredvid och säger
rem sedan vem som ritade sidan, grafikkortet eller processorn.
cd /d "%~dp0"
set "LOGG=%~dp0vy-logg.txt"

echo Vy öppnas med sidan sprites.
echo Jämför med bilden du fick, och stäng fönstret när du har tittat klart.
echo.
"%~dp0vy-shell.exe" "%~dp0sprites.vyp" 2> "%LOGG%"

echo.
echo ------------------------------------------------------------------
findstr /c:"sprites drawn by the shader" "%LOGG%" >nul && goto kortet
findstr /c:"sprites left to the software path" "%LOGG%" >nul && goto vagrade
findstr /c:"presentation:" "%LOGG%" >nul && goto utan_gl
goto ingen_rad

:kortet
echo GRAFIKKORTET RITADE SPRITES.
echo Kortet ritade provbilderna när fönstret öppnades och fick exakt
echo samma bildpunkter som processorn. Det var det som skulle prövas.
goto slut

:vagrade
echo PROCESSORN RITADE SPRITES, INTE GRAFIKKORTET.
echo Kortet ritade sidan i övrigt men klarade inte provbilderna, eller
echo kunde inte pröva dem. Sidan ska ändå se rätt ut. Skälet står i loggen.
goto slut

:utan_gl
echo PROCESSORN RITADE HELA SIDAN.
echo Vy använde inte grafikkortet alls på den här datorn. Skälet står i loggen.
goto slut

:ingen_rad
echo Vy skrev ingenting om hur sidan ritades. Kanske öppnades inget fönster.

:slut
echo.
echo Raden ur loggen:
findstr /c:"presentation:" /c:"GL failed" /c:"GL not used" /c:"no GL" "%LOGG%"
echo ------------------------------------------------------------------
echo Hela loggen ligger i vy-logg.txt i samma mapp.
echo.
pause
