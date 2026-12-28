# Min sida

En sida för Vy, och allt som behövs för att den ska bli en egen sajt: det här repot och en värd som
bygger en `Dockerfile`, till exempel Railway. Inget behöver installeras på den egna datorn.

- **Kom igång:** <https://github.com/hammandevab/vy/blob/main/docs/RAILWAY.md>
- **Bygg med Claude:** be den läsa `CLAUDE.md` här i repot och säg vad sidan ska vara.
- **Sidan** är `src/lib.rs`. **Vad den heter och får göra** står i `manifest.json`.
- **Inloggning ingår.** Den som besöker sidan loggar in med sitt Vy-ID från <https://www.vyber.se>, och är
  samma person på alla sajter som tar det. Du ställer inte in något; `VY_ID_TRUST=nej` stänger av det.
