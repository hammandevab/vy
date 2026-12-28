# Min sida

En sida för Vy, och allt som behövs för att den ska bli en egen sajt: det här repot och en värd som
bygger en `Dockerfile`, till exempel Railway. Inget behöver installeras på den egna datorn.

- **Kom igång:** <https://github.com/hammandevab/vy/blob/main/docs/RAILWAY.md>
- **Bygg med Claude:** be den läsa `CLAUDE.md` här i repot och säg vad sidan ska vara.
- **Sidan** är `src/lib.rs`. **Vad den heter och får göra** står i `manifest.json`.
- **Inloggning med Vy-ID.** Ska sidan veta vem besökaren är begär den det i `manifest.json`: `"abi": "1.4"` och
  `identity` bland `capabilities` (Claude vet hur). Då visas "Logga in", och besökaren är samma person som på
  <https://www.vyber.se> och alla andra sajter som tar Vy-ID. På servern ställer du inte in något;
  `VY_ID_TRUST=nej` stänger av det.
