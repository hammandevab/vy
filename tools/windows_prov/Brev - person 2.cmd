@echo off
chcp 65001 >nul
rem Provbygget för Windows (.github/workflows/windows-prov.yml): öppnar
rem sidan Brev (modules/brev, ABI 1.8, SPEC bilaga J och K, under arbete) från den
rem publika servern, som är ID-tjänst och har Brevs relä. Två filer, en för
rem person 1 och en för person 2, ger två plånböcker och två Vy-ID på samma
rem dator: var och en har sin egen mapp för klientens data (VY_DATA_DIR,
rem brev-person-2 här bredvid), och ID-tjänsten är redan vald
rem (VY_ID_SERVICE). Adressen har ingen nyckel i DNS, så Vy frågar först om
rem sidan får kontakta sin egen server (SPEC-7.4.7). Klientens logg hamnar i
rem vy-logg-brev-2.txt i samma mapp. Inget riktigt brev: Brev är inte
rem granskat av någon kryptograf än (docs/brev/README.md, beslut 4).
cd /d "%~dp0"
echo Brev, person 2. Vy öppnas med Brev från servern på internet.
echo Öppna också "Brev - person 1.cmd": två fönster, två olika Vy-ID.
echo.
echo   1. Vy frågar om sidan får kontakta sin egen server: svara Tillåt.
echo   2. Tryck "Anslut till Brev". Vy frågar i sin rad överst: välj
echo      "Logga in", och sedan "Skapa konto". Välj ett eget namn,
echo      3-20 tecken: små bokstäver a-z, siffror och _, en bokstav först.
echo      Person 1 och person 2 ska ha olika namn. Lösenordet: minst tio tecken.
echo   3. Vy frågar om sidan får använda Brev: svara Tillåt.
echo   4. Skriv den andra personens namn i rutan och tryck "Lägg till".
echo   5. Tryck i skrivfältet nere ("Skriv till ..."). Vy frågar en gång om
echo      du vill skriva till det kontot: svara ja.
echo   6. Skriv brevet i fältet och tryck Enter. Texten stannar i Vy: sidan
echo      ser den aldrig. Brevet kommer fram i det andra fönstret. Svara
echo      därifrån: tryck i fältet, skriv och tryck Enter.
echo.
echo Skriv inget hemligt: Brev är ett prov och inte granskat än.
set "VY_DATA_DIR=%~dp0brev-person-2"
set "VY_ID_SERVICE=vy-production-d83b.up.railway.app"
"%~dp0vy-shell.exe" "vy://vy-production-d83b.up.railway.app/brev" 2> "%~dp0vy-logg-brev-2.txt"
