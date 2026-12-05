@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): startar en
rem liten Vy-server på den här datorn och öppnar exempelsidan Arena
rem (modules/arena) mot den. Arena är ett spel för två till tio i ett rum på
rem servern (docs/multiplayer/README.md). Servern lyssnar bara på den här
rem datorn (127.0.0.1), på porten som står i arena-sajt\port.txt.
rem Klientens logg hamnar i vy-logg-arena.txt i samma mapp.
cd /d "%~dp0"
set /p PORT=<"%~dp0arena-sajt\port.txt"
echo Arena: en liten server startar på den här datorn, och Vy öppnas mot den.
echo.
echo   Spring:        W A S D eller piltangenterna
echo   Sikta:         pekaren
echo   Skjut:         vänster musknapp
echo   Lägg till bot: B        Ta bort bot: N
echo.
echo Tryck B några gånger för att få motståndare.
echo Vill du se en spelare till: dubbelklicka på den här filen en gång till.
echo.
echo Servern syns som ett litet fönster som heter "Vy-server Arena".
echo Stäng det när du har spelat klart.
start "Vy-server Arena" /min "%~dp0vy-serve.exe" --dir "%~dp0arena-sajt" --port %PORT% --bind 127.0.0.1 --host-name localhost:%PORT% --public-key "%~dp0arena-sajt\dev.key.pub" --quiet
rem Servern hinner upp innan klienten frågar.
ping -n 2 127.0.0.1 >nul
"%~dp0vy-shell.exe" vy://localhost:%PORT%/arena 2> "%~dp0vy-logg-arena.txt"
