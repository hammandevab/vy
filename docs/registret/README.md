# Registret: alla sidor och spel som har funnits

Ägaren, 31 december 2026: "Sen måste vi ha någon form av länk som gör att vi kan ha koll på alla sidor och spel som
någonsin körts i eller byggs i vy."

Länken är `https://www.vyber.se/alla`. Den som är inloggad med ett av ägarens konton ser listan. Alla andra får veta att
sidan är för sajtens ägare, och inget av vad som står i den.

## Vad som står där

| Slag | Hur den kommer dit |
| --- | --- |
| utlagd här | någon publicerar en sida på vyber.se, själv eller genom sin assistent |
| byggd, inte utlagd | någon bygger en sida på vyber.se: genom kopplingen, eller med `vy-dev build --remote` |
| sajtens egen | sidan ligger i sajtens avbild |
| på en annan server | sajtens första sida visar den (`sajt/flagships.json`), eller så skriver ägaren in adressen på `/alla` |

En rad har sidans namn och adress, kontot, när den först och senast syntes, och hur många gånger den har byggts och lagts
ut. Tas en sida bort står raden kvar och säger det, och då kan den strykas. En sida som byggs med ett namn och läggs ut med ett
annat är en och samma rad. `/bygg` säger till den som bygger att sajtens ägare ser det här.

## Vad som inte står där

- **Sidor som byggs på egen dator och läggs på en egen server.** De talar inte om att de finns, och klienten talar inte om
  vad någon öppnar. Skriv in dem för hand. Att en server själv ska få anmäla sina sidor är nästa steg, och då bara när den
  som har servern har sagt ja.
- **Vem som har besökt en sida, eller hur många.** Det räknas inte.
- **Ett konto som har tagits bort.** Dess rader tas bort med det, och skulle någon bli kvar går den vid nästa start.

## Så slås det på

`VY_SIDOR_OWNERS=<namn>` hos Railway, på tjänsten `vy`: kontonamnen (Vy-ID) som får se listan, åtskilda med blanksteg och
skrivna precis som de heter. Utan den finns `/alla` inte, men registret förs ändå. Det ligger i `registret.txt` bland
användarnas sidor på volymen, högst 20 000 rader och högst 500 för ett konto. Blir det fullt går först de äldsta som bara har
byggts och sedan de äldsta som är borttagna; räcker inte det säger `/alla` att registret är fullt. En rad som inte går att läsa
hoppas över, och filen som den var läggs undan som `registret.trasig`.

Skriv namnet precis rätt, och skapa kontot först: står där ett namn som inget konto har får den som skapar det se listan.
Servern säger till vid start när det är så. Ett namn som har varit ett kontos får ingen annan.
