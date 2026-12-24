# PR #126 – En `MANY`:s instanser i ett anrop till grafikkortet

Granskat: `b21a90a` mot `github/grafik-fjarran`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Grafikkortet ritar alla exemplar av en modell (en `MANY`) med ett anrop i stället för ett per exemplar.
Exemplarens lägen och färger läggs i en gemensam buffert på kortet.

**Spec-id som berörs.** SPEC-L.17.1, oförändrad. Specen har ingen ny mening: hur kortet ritar är klientens sak.

**Risk.** Sidan bestämmer hur stor bufferten blir. Släpps den inte äter sidan upp grafikkortets minne för alla flikar.

## Hur stor blir bufferten, och släpps den?

En lista får ha 65 536 instanser, så bufferten blir högst 6,3 MB. Det finns en, och den skrivs om varje bild. Problemet är
när den ska släppas.

## Fynd

**Rättas före merge**

1. **Bufferten släpps inte, och en sida kan samla på sig många** (`gl3d.rs:3276` och `gl3d.rs:1331`). När en bild saknar 3D
   tar klienten bort bufferten. Men modellen som ritades med den pekar fortfarande på den, och då behåller OpenGL minnet
   tills modellen försvinner, 600 bilder senare. Nästa bild med 3D gör en ny buffert.
   - *Så gör en elak sida:* den växlar mellan en bild med 3D och en tom, med en ny modell varje gång.
   - *Mätt i GL-vägen (Mesa):* 240 modeller tog minnet från 133 till 1 635 MB, alltså 6,3 MB per modell. Med samma modell
     hela tiden, eller utan tomma bilder emellan, stannade det vid drygt 200 MB.
   - *Budgeten hindrar det inte.* Inom sidans 8 ms ryms omkring 16 000 instanser, 1,6 MB per varv (räknat). Fler går också:
     en sida pausas först när två bilder i rad är för dyra (SPEC-5.3.3), och varannan är tom.
   - *Rättning jag provade:* töm bufferten (skriv noll byte) i stället för att ta bort den. Då stannade minnet vid 211 MB.

**Kan vänta.** Inga.

**Bevis.** CI är grön. Enhetstestet visar att en följd blir ett anrop med rätt läge, normal och färg. Jag jämförde också
speglade instanser i vind, med vatten, spegling och två skuggkartor mot referensen: 0,004 % av pixlarna avviker (gränsen är
0,5 %). Inga guldbilder ändrades.

**Nya beroenden.** Inga. Ett nytt anrop i GL-gränssnittet, även för webbvisningen.

**Hotbild.** Ingen ny ABI-import. Fynd 1 är nytt med den här PR:en.

**Inte prövat.** Ett riktigt grafikkort. Att minnet hålls kvar följer av hur OpenGL är beskrivet, men mätningen är från Mesa.
Webbvisningen i Chrome har samma kod men är inte mätt.

**Rekommendation.** Merge efter fynd 1. Det är några rader på toppen.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat** så som granskaren provade: bufferten töms när en bild saknar 3D och tas inte bort.
