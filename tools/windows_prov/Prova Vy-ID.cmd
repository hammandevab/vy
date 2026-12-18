@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): startar en
rem liten Vy-server på den här datorn, som också är ID-tjänst, och öppnar
rem referenssidan Intyg (modules/intyg) mot den. Intyg ber klienten intyga
rem vem du är (ABI 1.4, SPEC bilaga G, under arbete): det är här du provar
rem att skapa ett Vy-ID, logga in och svara på frågan om sidan får veta vem
rem du är. Servern lyssnar bara på den här datorn (127.0.0.1), på porten som
rem står i arena-sajt\port.txt; det är samma server som "Spela Arena.cmd"
rem startar. Kontona ligger i mappen vy-id-konton här bredvid och finns bara
rem på den här datorn. Klientens logg hamnar i vy-logg-intyg.txt.
cd /d "%~dp0"
set /p PORT=<"%~dp0arena-sajt\port.txt"
set "STATUS=http://127.0.0.1:%PORT%/.well-known/vy-id"
echo Vy-ID: en liten server startar på den här datorn, och VyberWeb öppnas mot den.
echo.
echo   1. Tryck på knappen "Visa vem jag är" i sidan.
echo   2. Raden med adressen blir gul: VyberWeb frågar om du vill logga in.
echo      Välj "Logga in".
echo   3. VyberWebs övre del blir ett formulär. ID-tjänsten är redan ifylld
echo      (127.0.0.1:%PORT%, den lilla servern). Skriv ett namn, 3-20 tecken:
echo      små bokstäver a-z, siffror och _, med en bokstav först.
echo      Skriv ett lösenord på minst tio tecken och välj "Skapa konto".
echo   4. VyberWeb frågar om sidan får veta vem du är. Välj "Tillåt".
echo   5. Sidan visar ditt namn och kontonummer.
echo.
echo   Prova också: "Neka" i stället för "Tillåt", klicka på "identity" i
echo   adressfältet, och knappen "Vy-ID" till höger om adressfältet, där
echo   du loggar ut. Logga ut när du har provat klart.
echo.
echo Servern syns som ett litet fönster som heter "Vy-server".
echo Stäng det när du är klar. Kontot finns bara på den här datorn.

rem Servern startas om ID-tjänsten inte redan svarar, och klienten öppnas
rem först när den gör det (högst tjugo försök, ungefär en sekund isär).
rem curl.exe följer med Windows 10 och 11; utan den startas servern och får
rem två sekunder.
where curl.exe >nul 2>nul
if errorlevel 1 goto utan_curl
curl.exe -f -s -o nul --max-time 2 "%STATUS%"
if not errorlevel 1 goto uppe
call :starta
set TRY=0
:vanta
curl.exe -f -s -o nul --max-time 2 "%STATUS%"
if not errorlevel 1 goto uppe
set /a TRY+=1
if %TRY% GEQ 20 goto svarar_inte
ping -n 2 127.0.0.1 >nul
goto vanta

:svarar_inte
echo.
echo ID-TJÄNSTEN SVARAR INTE. Om ett fönster som heter "Vy-server Arena" eller
echo "Vy-server" redan är öppet från ett äldre provbygge: stäng det och
echo dubbelklicka på den här filen igen.
goto uppe

:utan_curl
call :starta
ping -n 3 127.0.0.1 >nul

:uppe
rem Klienten fyller i den ID-tjänst du själv har valt, annars VyberWebs egen
rem (www.vyber.se), aldrig sajtens. Här väljer den här filen åt dig: den lilla
rem servern. Efter en
rem inloggning minns klienten tjänsten själv.
set "VY_ID_SERVICE=127.0.0.1:%PORT%"
rem VY_PROV_ARGS är tom när du dubbelklickar. Arbetsflödet som bygger
rem provbygget sätter den, så att klienten tar en bild och avslutar i
rem stället för att öppna ett fönster.
"%~dp0VyberWeb.exe" %VY_PROV_ARGS% vy://127.0.0.1:%PORT%/intyg 2> "%~dp0vy-logg-intyg.txt"
exit /b %ERRORLEVEL%

:starta
echo Servern startas.
rem STARTAD läses av arbetsflödet som bygger provbygget, för att se att
rem servern startas här.
set STARTAD=1
start "Vy-server" /min "%~dp0vy-serve.exe" --dir "%~dp0arena-sajt" --port %PORT% --bind 127.0.0.1 --host-name 127.0.0.1:%PORT% --public-key "%~dp0arena-sajt\dev.key.pub" --id-dir "%~dp0vy-id-konton" --quiet
exit /b 0
