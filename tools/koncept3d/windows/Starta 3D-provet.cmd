@echo off
chcp 65001 >nul
rem 3D-provet (.github/workflows/koncept3d.yml, docs/3d-lager): ritar förslagets
rem scen med grafikkortet, jämför med facit, mäter tiden och visar scenen.
cd /d "%~dp0"
if exist "%~dp0rapport.txt" del /q "%~dp0rapport.txt"
del /q "%~dp0din-bild-*.png" 2>nul
echo Vy 3D-prov. Ett fönster öppnas och mäter i några sekunder.
echo Sedan visar det scenen tills du trycker Esc eller stänger det.
echo.
"%~dp0vy-3d-prov.exe"
echo.
if exist "%~dp0rapport.txt" goto klart
echo Provet skrev ingen rapport. Ta en skärmbild av det här fönstret.
goto slut
:klart
echo Klart. Skicka filen rapport.txt till Claude.
:slut
pause
