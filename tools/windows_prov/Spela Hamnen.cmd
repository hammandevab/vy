@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem striden Hamnen (modules/hamnen) i VyberWeb, sparar klientens logg
rem bredvid och säger sedan vem som ritade 3D-lagret och hur lång tid
rem bilderna tog. Hamnen kräver ABI 1.9 och ett grafikkort: det ritas med
rem linjärt ljus och i ritstil (SPEC-11.3.4).
rem
rem Med VY_PROV_LOGG satt till en befintlig logg startas inte VyberWeb: då läses
rem den loggen. Så prövar arbetsflödet besluten nedan utan fönster.
rem Strängarna som söks är klientens egna rader (crates/vy-shell/src/
rem shell.rs, window.rs och gl.rs, och crates/vy-render/src/gl.rs), och
rem ett test i vy-shell håller dem dit.
rem Varje findstr söker en sträng: flera strängar av olika längd i samma
rem anrop kan missas av findstr.
cd /d "%~dp0"
if defined VY_PROV_LOGG (
  set "LOGG=%VY_PROV_LOGG%"
  goto bedom
)
set "LOGG=%~dp0vy-logg-hamnen.txt"

echo VyberWeb öppnas med Hamnen: en kaj i solnedgång och 140 skuggor. Först
echo laddas hamnen, figurerna och ljuden, det tar en sekund eller två.
echo.
echo   WASD eller pilarna                gå
echo   J eller vänster musknapp          slå, om och om igen; svärdet tar alla i sin båge
echo   Mellanslag eller höger musknapp   rulla undan
echo   E                                 släpp ljuset när mätaren är full
echo   Enter                             börja, och börja om
echo.
echo Stäng fönstret när du har spelat klart.
echo.
"%~dp0VyberWeb.exe" "%~dp0hamnen.vyp" 2> "%LOGG%"

:bedom
echo.
echo ------------------------------------------------------------------
findstr /i /c:"GL failed" "%LOGG%" >nul && goto slutade
findstr /i /c:"GL cannot draw the 3D layer" "%LOGG%" >nul && goto klarade_inte
findstr /i /c:"too heavy for this GPU" "%LOGG%" >nul && goto for_tung
findstr /i /c:"3D layer drawn by the GPU" "%LOGG%" >nul && goto kortet
findstr /i /c:"3D layer left out" "%LOGG%" >nul && goto utelamnat
findstr /i /c:"3D layer drawn by the CPU" "%LOGG%" >nul && goto processorn
goto ingen_rad

:kortet
echo GRAFIKKORTET RITADE 3D-LAGRET.
echo Scenen ritades av grafikkortet, i ritstil, som den ska.
goto slut

:for_tung
echo SCENEN VAR FÖR TUNG FÖR GRAFIKKORTET.
echo Flera bilder tog mer än en halv sekund att rita, så VyberWeb slutade rita scenen
echo för att fönstret inte ska stå still. Säg det till den som gav dig provet, och
echo skicka gärna med loggen.
goto slut

:slutade
echo GRAFIKKORTET SLUTADE RITA.
echo VyberWeb började med grafikkortet men gick under tiden över till
echo processorn, som inte kan rita Hamnen. Skälet står i loggen.
goto slut

:klarade_inte
echo GRAFIKKORTET KLARADE INTE 3D-LAGRET.
echo Grafikkortet ritade sidan, men kunde inte rita scenen. Hamnen
echo behöver grafikkortet, så då visas sidan utan scenen.
echo Skälet står i loggen, på raden som börjar med "GL cannot draw".
goto slut

:utelamnat
echo 3D-LAGRET VISADES INTE.
echo VyberWeb ritade utan grafikkort, och Hamnen kan bara ritas av ett grafikkort.
echo Då visas sidan utan scenen, och adressfältet säger att den behöver
echo ett grafikkort. Skälet till att grafikkortet inte användes står i loggen.
goto slut

:processorn
echo PROCESSORN RITADE 3D-LAGRET.
echo VyberWeb ritade utan grafikkort, och scenen var lätt nog för processorn.
goto slut

:ingen_rad
echo VyberWeb skrev ingenting om 3D-lagret. Kanske öppnades inget fönster, eller
echo så stängdes det innan scenen var laddad.

:slut
echo.
echo Raderna ur loggen:
findstr /i /c:"presentation:" "%LOGG%"
findstr /i /c:"GL failed" "%LOGG%"
findstr /i /c:"GL cannot draw the 3D layer" "%LOGG%"
findstr /i /c:"GL not used" "%LOGG%"
findstr /i /c:"no GL" "%LOGG%"
findstr /i /c:"3D layer on the GPU:" "%LOGG%"
echo ------------------------------------------------------------------
echo Hela loggen ligger i vy-logg-hamnen.txt i samma mapp. Skicka gärna
echo raden som börjar med "3D layer on the GPU", den säger hur lång tid
echo varje bild tog.
echo.
pause
