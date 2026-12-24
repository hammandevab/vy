# PR #121 – Material i 3D-lagret (`dl_matter`), och Däckets lyktor som lyser

Granskat: `b410dbb` mot `github/grafik-manga`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En bild kan få en karta, en andra bild som säger var ytan glänser och var den lyser av sig själv.
Däckets lyktor har en.

**Spec-id som berörs.** Nya: SPEC-L.18.1–L.18.5 och L.19.1. Ändrade: SPEC-9.3.3, L.2.3, L.14.1 och L.16.1. Inget fryst
är rört.

**Risk.** Sidan pekar ut två bilder med nummer. Fel nummer eller fel form på kartan får inte läsa utanför bilden.

## Vilka bilder godtas?

Nummer 0 nekas, och nummer utanför paketet också. Kartan måste gå att avkoda och vara kvadratisk med en 2-potens till
sida, högst 1024. Den som ritar prövar samma sak igen, och en karta som inte håller gäller då ingen yta. Jag tog bort
kontrollen av formen, och testet föll. Kartan ryms i samma tak för avkodade bilder som alla andra.

## Fynd

**I PR:en.** Inga.

**Utanför PR:en, bör rättas på toppen.** En övertagen flikprocess kan låsa fönstret. En vanlig sida kan det inte, för
importerna säger nej. Båda felen är äldre än den här traven; jag fann det första när jag jämförde med `MATTER`, som gör rätt.

1. **Dubbletter av `RELIEF` letas upp innan antalet är prövat** (`scene3d.rs:201`, från ABI 1.6). Varje par jämförs. En
   lista på 7 MB med en miljon `RELIEF` höll `layer` i 30 sekunder, och en lista får vara 32 MB. Pröva antalet först, som
   för `MATTER`: 131 072 av dem nekas på 4 ms.
2. **Avkodaren räknar inte opkoderna** (`vy-dl/src/lib.rs:2835`). SPEC-6.1.6 säger högst 65 536, men bara importerna håller
   det. En byte i listan kan bli 176 byte i minnet: 2 MB blev 352 MB, och 32 MB skulle bli omkring 5,9 GB (räknat). Neka i
   avkodaren vid 65 536; det tar bort det mesta av fynd 1 också.

**Bevis.** CI är grön. Ett avsiktligt fel i glansen fångades. GL-testets fall är gröna (Mesa): högst 0,001 % av pixlarna
avviker. Guldbilder: Däckets två, knappt märkbart, för att lyktorna lyser.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-material.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Fynden 1 och 2 genom ett riktigt fönster: jag körde klientens egna funktioner.

**Rekommendation.** Merge. Rätta de två äldre fynden på toppen, före nästa släppta klient.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Antalet prövas före jämförelsen, på ett ställe för alla sex opkoderna som säger något om en bild
  (`one_an_image`, `spec_i_2_6_too_many_are_refused_before_they_are_compared`).
- **Fynd 2: rättat.** Avkodaren nekar den 65 537:e opkoden (`spec_6_1_6_the_decoder_holds_the_op_limit`).
