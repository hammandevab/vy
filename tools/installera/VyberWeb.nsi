; Installeraren för VyberWeb på Windows (NSIS 3):
;
;   makensis -DVERSION=0.9.0 -DEXE=/hel/väg/VyberWeb.exe -DUT=/hel/väg/VyberWeb-installera.exe VyberWeb.nsi
;
; Den lägger programmet under användarens egen mapp och ber aldrig om
; administratörens lösenord: ett program, en genväg i Start, länkarna vy:// och en rad under
; "Installerade appar" som tar bort alltihop. Den hämtar inget från nätet. Med /S går den
; tyst, som provet i .github/workflows/windows-prov.yml kör den.

Unicode true
!ifndef VERSION
  !error "VERSION saknas"
!endif
!ifndef EXE
  !error "EXE saknas"
!endif
!ifndef UT
  !define UT "VyberWeb-installera.exe"
!endif
!define BILDER "../../assets/logga"
!define NYCKEL "Software\Microsoft\Windows\CurrentVersion\Uninstall\VyberWeb"

Name "VyberWeb"
OutFile "${UT}"
InstallDir "$LOCALAPPDATA\Programs\VyberWeb"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "www.vyber.se"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "VyberWeb"
VIAddVersionKey /LANG=0 "FileDescription" "Installerar VyberWeb"
VIAddVersionKey /LANG=0 "CompanyName" "Viberand AB"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "MIT"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "${BILDER}/vy.ico"
!define MUI_UNICON "${BILDER}/vy.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "${BILDER}/installera-rad.bmp"
!define MUI_HEADERIMAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_WELCOMEFINISHPAGE_BITMAP "${BILDER}/installera-sida.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "$(HEJ)"
!define MUI_WELCOMEPAGE_TEXT "$(HEJTEXT)"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(KLART)"
!define MUI_FINISHPAGE_TEXT "$(KLARTTEXT)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\VyberWeb.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(STARTA)"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(SKRIVBORD)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION Skrivbordet
!insertmacro MUI_PAGE_FINISH

!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(TABORT)"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Swedish"
!insertmacro MUI_LANGUAGE "English"

LangString HEJ ${LANG_SWEDISH} "Välkommen till VyberWeb"
LangString HEJ ${LANG_ENGLISH} "Welcome to VyberWeb"
LangString HEJTEXT ${LANG_SWEDISH} "VyberWeb öppnar sidor och spel som är små program och ritar sig själva, var och en i sin egen sandlåda.$\r$\n$\r$\nDet installeras bara för dig, i din egen mapp, och du kan ta bort det när du vill under Installerade appar.$\r$\n$\r$\nVersion ${VERSION}"
LangString HEJTEXT ${LANG_ENGLISH} "VyberWeb opens pages and games that are small programs and draw themselves, each in a sandbox of its own.$\r$\n$\r$\nIt is installed for you only, in your own folder, and you can remove it whenever you like under Installed apps.$\r$\n$\r$\nVersion ${VERSION}"
LangString KLART ${LANG_SWEDISH} "Klart"
LangString KLART ${LANG_ENGLISH} "Done"
LangString KLARTTEXT ${LANG_SWEDISH} "VyberWeb finns nu i Start. Länkar som börjar med vy:// öppnas där."
LangString KLARTTEXT ${LANG_ENGLISH} "VyberWeb is in Start now. Links that begin with vy:// open there."
LangString STARTA ${LANG_SWEDISH} "Starta VyberWeb"
LangString STARTA ${LANG_ENGLISH} "Start VyberWeb"
LangString SKRIVBORD ${LANG_SWEDISH} "Lägg en genväg på skrivbordet"
LangString SKRIVBORD ${LANG_ENGLISH} "Put a shortcut on the desktop"
LangString TABORT ${LANG_SWEDISH} "VyberWeb tas bort från datorn. Ditt Vy-ID och det sidor har sparat ligger kvar, om du installerar igen."
LangString TABORT ${LANG_ENGLISH} "VyberWeb is removed from the computer. Your Vy-ID and what pages have saved stay, should you install it again."
LangString STANG ${LANG_SWEDISH} "VyberWeb är igång. Stäng det och försök igen."
LangString STANG ${LANG_ENGLISH} "VyberWeb is running. Close it and try again."

; Väntar tills programmet inte körs: Windows byter inte ut ett som gör det.
!macro INTE_IGANG UN
Function ${UN}InteIgang
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\VyberWeb.exe"
      Return
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\VyberWeb.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      Return
    ${EndIf}
    ${If} ${Silent}
      SetErrorLevel 3
      Quit
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(STANG)" IDRETRY +2
    Quit
  ${Loop}
FunctionEnd
!macroend
!insertmacro INTE_IGANG ""
!insertmacro INTE_IGANG "un."

Function Skrivbordet
  CreateShortCut "$DESKTOP\VyberWeb.lnk" "$INSTDIR\VyberWeb.exe"
FunctionEnd

Section
  SetShellVarContext current
  Call InteIgang
  SetOutPath "$INSTDIR"
  File "/oname=VyberWeb.exe" "${EXE}"
  File "/oname=LICENS.txt" "../../LICENSE"
  WriteUninstaller "$INSTDIR\Ta bort VyberWeb.exe"
  CreateShortCut "$SMPROGRAMS\VyberWeb.lnk" "$INSTDIR\VyberWeb.exe"

  ; vy:// i webbläsare, brev och chattar. Adressen är ett enda ord efter --open, och programmet
  ; läser ingenting i den som en flagga (Source::linked i crates/vy-shell).
  WriteRegStr HKCU "Software\Classes\vy" "" "URL:VyberWeb"
  WriteRegStr HKCU "Software\Classes\vy" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\vy\DefaultIcon" "" '"$INSTDIR\VyberWeb.exe",0'
  WriteRegStr HKCU "Software\Classes\vy\shell\open\command" "" '"$INSTDIR\VyberWeb.exe" --open "%1"'

  WriteRegStr HKCU "${NYCKEL}" "DisplayName" "VyberWeb"
  WriteRegStr HKCU "${NYCKEL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${NYCKEL}" "DisplayIcon" '"$INSTDIR\VyberWeb.exe",0'
  WriteRegStr HKCU "${NYCKEL}" "Publisher" "Viberand AB"
  WriteRegStr HKCU "${NYCKEL}" "URLInfoAbout" "https://www.vyber.se"
  WriteRegStr HKCU "${NYCKEL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${NYCKEL}" "UninstallString" '"$INSTDIR\Ta bort VyberWeb.exe"'
  WriteRegStr HKCU "${NYCKEL}" "QuietUninstallString" '"$INSTDIR\Ta bort VyberWeb.exe" /S'
  WriteRegDWORD HKCU "${NYCKEL}" "NoModify" 1
  WriteRegDWORD HKCU "${NYCKEL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${NYCKEL}" "EstimatedSize" "$0"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Call un.InteIgang
  Delete "$INSTDIR\VyberWeb.exe"
  Delete "$INSTDIR\LICENS.txt"
  Delete "$INSTDIR\Ta bort VyberWeb.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\VyberWeb.lnk"
  Delete "$DESKTOP\VyberWeb.lnk"
  ; Bara om länkarna fortfarande går till det här programmet.
  ReadRegStr $0 HKCU "Software\Classes\vy\shell\open\command" ""
  ${If} $0 == '"$INSTDIR\VyberWeb.exe" --open "%1"'
    DeleteRegKey HKCU "Software\Classes\vy"
  ${EndIf}
  DeleteRegKey HKCU "${NYCKEL}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
