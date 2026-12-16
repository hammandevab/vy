@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem referenssidan sprites i VyberWeb, sparar klientens logg bredvid och säger
rem sedan vem som ritade sidan, grafikkortet eller processorn.
rem
rem Med VY_PROV_LOGG satt till en befintlig logg startas inte VyberWeb: då läses
rem den loggen. Så prövar arbetsflödet besluten nedan utan fönster.
rem Strängarna som söks är klientens egna rader (crates/vy-shell/src/
rem window.rs och gl.rs), och ett test i vy-shell håller dem dit. Varje findstr söker en sträng: flera strängar av olika längd
rem i samma anrop kan missas av findstr.
cd /d "%~dp0"
if defined VY_PROV_LOGG (
  set "LOGG=%VY_PROV_LOGG%"
  goto bedom
)
set "LOGG=%~dp0vy-logg.txt"

echo VyberWeb öppnas med sidan sprites.
echo Jämför med bilden du fick, och stäng fönstret när du har tittat klart.
echo.
"%~dp0VyberWeb.exe" "%~dp0sprites.vyp" 2> "%LOGG%"

:bedom
echo.
echo ------------------------------------------------------------------
findstr /i /c:"GL failed" "%LOGG%" >nul && goto slutade
findstr /i /c:"sprites drawn by the shader" "%LOGG%" >nul && goto kortet
findstr /i /c:"sprites left to the software path" "%LOGG%" >nul && goto vagrade
findstr /i /c:"presentation:" "%LOGG%" >nul && goto utan_gl
goto ingen_rad

:kortet
echo GRAFIKKORTET RITADE SPRITES.
echo Kortet ritade provbilderna när fönstret öppnades och fick exakt
echo samma bildpunkter som processorn. Det var det som skulle prövas.
goto slut

:slutade
echo GRAFIKKORTET SLUTADE RITA.
echo VyberWeb började med grafikkortet men gick under tiden över till
echo processorn. Sidan ska ändå se rätt ut. Skälet står i loggen.
goto slut

:vagrade
echo PROCESSORN RITADE SPRITES, INTE GRAFIKKORTET.
echo Kortet ritade sidan i övrigt men klarade inte provbilderna, eller
echo kunde inte pröva dem. Sidan ska ändå se rätt ut. Skälet står i loggen.
goto slut

:utan_gl
echo PROCESSORN RITADE HELA SIDAN.
echo VyberWeb använde inte grafikkortet alls på den här datorn. Skälet står i loggen.
goto slut

:ingen_rad
echo VyberWeb skrev ingenting om hur sidan ritades. Kanske öppnades inget fönster.

:slut
echo.
echo Raderna ur loggen:
findstr /i /c:"presentation:" "%LOGG%"
findstr /i /c:"GL failed" "%LOGG%"
findstr /i /c:"GL not used" "%LOGG%"
findstr /i /c:"no GL" "%LOGG%"
echo ------------------------------------------------------------------
echo Hela loggen ligger i vy-logg.txt i samma mapp.
echo.
pause
