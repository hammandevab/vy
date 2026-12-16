@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): startar en
rem liten Vy-server på den här datorn och öppnar exempelsidan Arena
rem (modules/arena) mot den. Arena är ett spel för två till tio i ett rum på
rem servern (docs/multiplayer/README.md). Servern lyssnar bara på den här
rem datorn (127.0.0.1), på porten som står i arena-sajt\port.txt. Adressen
rem är 127.0.0.1 och inte localhost, som Windows kan slå upp till ::1 där
rem servern inte lyssnar.
rem
rem Filen kan startas flera gånger: varje gång öppnas ett fönster till, mot
rem samma server. Det första fönstrets logg hamnar i vy-logg-arena.txt, nästa
rem i vy-logg-arena-2.txt och så vidare.
cd /d "%~dp0"
set /p PORT=<"%~dp0arena-sajt\port.txt"
set "STATUS=http://127.0.0.1:%PORT%/_vy/room/arena"
echo Arena: en liten server startar på den här datorn, och VyberWeb öppnas mot den.
echo.
echo   Startmenyn: välj spel och tryck Spela nu (eller Enter).
echo   Eget rum: skriv en kod och ge den till den du vill spela med.
echo   Musen låses när du kommer in. Escape släpper den och visar pausmenyn.
echo   Gå:      W A S D          Smyg: Skift
echo   Spurta:  V, eller W två gånger snabbt   Glid: Ctrl två gånger snabbt
echo   Hoppa:   mellanslag (mot en kant: klättra upp)   Ducka: Ctrl
echo   Skjut:   vänster musknapp   Sikte: höger   Ladda: R
echo   Granater: 4 5 6 tar fram, vänster musknapp kastar
echo   Köp:     B                Ställning: Tab
echo   Musens känslighet, ljudstyrka och omvänd mus: i menyn
echo   Ljud:    hörs när du har klickat i fönstret. Ctrl+M tystar.
echo.
echo Bottar fyller lagen, så du kan spela direkt.
echo Vill du se en spelare till: dubbelklicka på den här filen en gång till.
echo.
echo Servern syns som ett litet fönster som heter "Vy-server".
echo Stäng det när du har spelat klart.

rem Servern startas om den inte redan svarar, och klienten öppnas först när
rem den gör det (högst tjugo försök, ungefär en sekund isär). curl.exe följer
rem med Windows 10 och 11; utan den startas servern och får två sekunder.
where curl.exe >nul 2>nul
if errorlevel 1 goto utan_curl
curl.exe -s -o nul --max-time 2 "%STATUS%"
if not errorlevel 1 goto uppe
call :starta
set TRY=0
:vanta
curl.exe -s -o nul --max-time 2 "%STATUS%"
if not errorlevel 1 goto uppe
set /a TRY+=1
if %TRY% GEQ 20 goto uppe
ping -n 2 127.0.0.1 >nul
goto vanta

:utan_curl
call :starta
ping -n 3 127.0.0.1 >nul

:uppe
rem Varje fönster har sin egen logg: cmd.exe kan inte skriva till en fil som
rem ett annat fönster redan skriver till. Raden med (call ) prövar om filen
rem går att öppna för skrivning, utan att ändra den.
set "LOG=%~dp0vy-logg-arena.txt"
set N=1
:logg
2>nul (>>"%LOG%" (call )) && goto oppna
set /a N+=1
set "LOG=%~dp0vy-logg-arena-%N%.txt"
if %N% LSS 20 goto logg

:oppna
rem VY_PROV_ARGS är tom när du dubbelklickar. Arbetsflödet som bygger
rem provbygget sätter den, så att klienten tar en bild och avslutar i
rem stället för att öppna ett fönster.
"%~dp0VyberWeb.exe" %VY_PROV_ARGS% vy://127.0.0.1:%PORT%/arena 2> "%LOG%"
exit /b %ERRORLEVEL%

:starta
echo Servern startas.
rem STARTAD läses av arbetsflödet som bygger provbygget, för att se att
rem servern startas första gången och inte den andra.
set STARTAD=1
rem Servern är också ID-tjänst (docs/identitet/README.md), för "Prova Vy-ID.cmd":
rem kontona ligger i mappen vy-id-konton här bredvid.
start "Vy-server" /min "%~dp0vy-serve.exe" --dir "%~dp0arena-sajt" --port %PORT% --bind 127.0.0.1 --host-name 127.0.0.1:%PORT% --public-key "%~dp0arena-sajt\dev.key.pub" --id-dir "%~dp0vy-id-konton" --quiet
exit /b 0
