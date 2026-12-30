# Registret: alla sidor och spel som har funnits

Ägaren, 31 december 2026: "Sen måste vi ha någon form av länk som gör att vi kan ha koll på alla sidor och spel som
någonsin körts i eller byggs i vy."

Länken är `https://www.vyber.se/alla`. Den som är inloggad med ett av ägarens konton ser listan; för alla andra finns den
inte.

## Vad som står där

| Slag | Hur den kommer dit |
| --- | --- |
| utlagd här | någon publicerar en sida på vyber.se, själv eller genom sin assistent |
| byggd, inte utlagd | någon bygger en sida på vyber.se: genom kopplingen, eller med `vy-dev build --remote` |
| sajtens egen | sidan ligger i sajtens avbild |
| på en annan server | sajtens första sida visar den (`sajt/flagships.json`), eller så skriver ägaren in adressen på `/alla` |

En rad har sidans namn och adress, kontot, när den först och senast syntes, och hur många gånger den har byggts och lagts
ut. Tas en sida bort står raden kvar och säger det.

## Vad som inte står där

- **Sidor som byggs på egen dator och läggs på en egen server.** De talar inte om att de finns, och klienten talar inte om
  vad någon öppnar. Skriv in dem för hand. Att en server själv ska få anmäla sina sidor är nästa steg, och då bara när den
  som har servern har sagt ja.
- **Vem som har besökt en sida, eller hur många.** Det räknas inte.
- **Ett konto som har tagits bort.** Dess rader tas bort med det.

## Så slås det på

`VY_SIDOR_OWNERS=<namn>` hos Railway, på tjänsten `vy`: kontonamnen (Vy-ID) som får se listan, åtskilda med blanksteg och
skrivna precis som de heter. Utan den finns `/alla` inte, men registret förs ändå. Det ligger i `registret.txt` bland
användarnas sidor på volymen, högst 20 000 rader; blir det fullt går de äldsta som bara har byggts.

Tar ägaren bort sitt konto ska namnet också tas ur `VY_SIDOR_OWNERS`: annars får den som skaffar namnet sedan se listan.
