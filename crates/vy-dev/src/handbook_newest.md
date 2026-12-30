**Vilken handbok ska du ha?** Det finns två, och de har samma elva delar först.

- **BYGGHANDBOK.md** har det som är låst (ABI 1.0–1.5). En sida för ABI 1.0–1.4 går att visa i den
  senaste släppta VyberWeb, v0.7.0, och 1.5 från v0.8.0, som inte är släppt än.
- **Den här** har dessutom det som är under arbete (ABI 1.6–1.10): figurer med skelett, många saker i
  en ritning, vatten, väder och tecknat ljus, ljud med plats och musik i lager. Välj den när sidan ska
  ligga på en egen sajt (del 12), där en vanlig webbläsare visar den. Del 13 är registret över allt en
  3D-scen kan ha, och del 14 visar hur det blir ett spel.

Tre saker följer med det nyaste:

- **Det kan ändras.** Sidan byggs mot en bestämd Vy: SDK:t i mappen `vy/` och verktygen i `Dockerfile`
  (`ARG VY=…`) är från samma commit, och `vy-dev upgrade` byter båda på en gång. Den här handboken gäller
  den commit den ligger på. Läs därför den som hör till ditt projekt:
  `https://github.com/hammandevab/vy/blob/<commit>/docs/BYGGHANDBOK-NY.md`, med commiten som står i
  `vy/LAS-MIG.md`.
- **En släppt VyberWeb visar bara sidans reservtext**, tills versionen är låst och släppt. Provbygget av
  VyberWeb för Windows, som byggs varje gång något ändras, visar den.
- **Webbläsaren har inte riktigt allt.** På en egen sajt når sidan bara sin egen sajt: sina rum och det den
  sparar per konto. Brev (`messaging`) och urklipp finns inte där. Skriv
  alltid en väg med tangenter och mus: alla har ingen handkontroll.

## Så arbetar ni när inget är installerat

Det här är vägen för den som bara har en webbläsare, en egen Claude, ett konto på GitHub och ett på Railway.
Avsnittet efter det här beskriver samma arbete med verktygen på den egna datorn.

1. **Repot.** Ett eget repo med innehållet i mappen `mall/` ur Vy:s repo, eller `mall-spel/` om det ska bli ett
   spel: den är ett helt litet 3D-spel med rum för fyra att ändra i. Assistenten måste kunna skriva i
   repot (Claude Code på webben eller Claude med GitHub kopplat). Kan den inte det skriver den hela filer
   här, och människan lägger in dem på GitHub själv: *Add file → Create new file*.
2. **Railway** bygger repot och ger en adress (del 12, "Kom igång"). Gör det först, med mallen som den är, så
   att ni vet att kedjan håller innan något eget finns i den.
3. **En sak i taget.** Assistenten ändrar `src/lib.rs`, och manifestet när det behövs, och pushar. Bygget på
   Railway är kontrollen: det kompilerar, prövar ABI:t och manifestet, och provkör sidan i några bilder.
   Kompilerar den inte, eller stämmer inte manifestet, ligger den förra sidan kvar. Be då om de sista raderna
   ur *Build Logs*.
4. **Läs raderna som börjar med `warning:`** i samma logg, också när bygget gick igenom.
   - `warning: a frame was drawn only in part`: ett fel mitt i en bild gjorde att resten av den inte ritades.
     Bilden kan ändå se hel ut.
   - `over the 8 ms frame budget`: en bild kostar för mycket. Sidan läggs ut ändå, och webbläsaren stoppar den.

   Att inget står där bevisar inte att allt är bra: provkörningen är de första bilderna, och ett spel som laddar
   i hundra bilder har inte hunnit rita sin värld än. Låt därför sidan skriva sitt eget senaste fel i ett hörn
   medan ni bygger.
5. **Titta** på `https://<adressen>/webb/<namn>` och be om en skärmbild. Utan den vet assistenten inte hur det
   blev.
6. **Räkna med väntan.** Första bygget tar lång tid, för då byggs Vy:s verktyg. Sedan tar varje bygge någon minut. Samla det som hör ihop i en
   push, men inte mer än att ni ser vad som gick fel.

Har assistenten en egen dator att köra på, som Claude Code på webben, kan den köra `cargo test` och
`cargo build --release --target wasm32-unknown-unknown` före varje push. Då hittas de flesta felen direkt.
