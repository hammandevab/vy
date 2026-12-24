# PR #146 – Ett paket får bära 128 MB filer, var och en högst 32 MB

Granskat: `ef93544` mot `github/last-mus-x11`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Taket för ett pakets bilder och filer är fyra gånger högre, och varje fil har fått ett eget tak.

**Spec-id som berörs.** SPEC-4.1.5 är ändrad, i samma commit som koden. Meningen hör inte till det frysta.

**Risk.** En främmande sida kan få klienten, eller den publika servern, att ta mer minne än den har.

## Fynd

**Rättas på toppen, före nästa släppta klient**

1. **En fil som nämns många gånger hämtas ur cachen utan att storleken prövas** (`vy-proto/src/fetch.rs`, `blob`).
   Manifestet får säga att en fil är 1 byte. Ligger filen redan i cachen lämnas den ut i sin helhet, en ny kopia per rad i
   manifestet, och först efteråt märks att storleken är fel. Det händer i klientens huvudprocess, före signaturen.

   | Prov | Minne som mest |
   | --- | --- |
   | manifest på 5 KB, en fil på 4 MB nämnd 61 gånger | 268 MB |
   | det största manifestet, en fil på 32 MB nämnd 839 gånger | omkring 26 GB (räknat) |

   Ett besök räcker, för första raden lägger filen i cachen. Felet är äldre än den här PR:en, men PR-texten lovar att
   storlekarna är prövade innan något hämtas. Neka när bytens antal inte är det manifestet säger, både ur cachen och från
   nätet.

2. **Ett paket på 5 KB tar 335 MB på servern** (`vy-serve/src/sidor.rs:1586` och `688`). PR-texten säger att publiceringens
   tak är lägre och inte ändras. Det gäller det packade paketet, 8 MB. Uppackat gäller klientens tak. Fyra filer med nollor
   blev ett paket på 5 015 byte, som tog 335 MB när det packades upp och 143 MB efteråt. Servern läser fyra uppladdningar
   och ger fyra svar samtidigt, alltså omkring 2,7 GB som mest (räknat), fyra gånger mer än förut. Att ladda upp kräver ett
   konto. Att sedan hämta sidorna kräver inget, och två sådana ryms inte i serverns cache, så varje hämtning packar upp på
   nytt. Ge servern ett eget tak för det uppackade, till exempel 32 MB.

**Kan vänta**

3. **Toppen i klienten är högre än PR-texten säger.** Den räknar med 128 MB. Uppackningen tar 335 MB en kort stund, för
   paketet finns då i två exemplar. Fliken gör likadant när den tar emot det.
4. **En äldre klient visar ett fel, inte sidans reservtext.** Den slutar läsa vid 43 MB och når aldrig manifestet
   (SPEC-4.3.3). Det går inte att rätta i efterhand; säg det i guiden till den som gör ett stort spel.
5. **En sida över 64 MB tömmer cachen för andra sidor** (`cache.rs:399`): den får plats ensam, och resten kastas.

**Bevis.** CI är grön. Proven ovan kördes mot klientens egna funktioner. Fem filer på 32 MB nekas, fyra godtas.

**Nya beroenden.** Inga.

**Hotbild.** Ändrad: fynd 1 och 2. `hotanalys-publicering.md` säger inget om uppackad storlek.

**Inte prövat.** Den publika servern, och ett paket på 128 MB genom ett riktigt fönster eller webbvisningen.

**Rekommendation.** Merge. Fynd 1 och 2 rättas på toppen före nästa släpp och före nästa version av servern.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** En fil som inte är så lång som manifestet säger lämnas inte ut, varken ur cachen eller från nätet
  (`spec_4_1_5_a_kept_file_is_held_to_its_size_too`).
- **Fynd 2: rättat.** Servern packar upp högst 32 MiB, både när ett paket tas emot och när det serveras
  (`a_package_of_zeros_is_refused_before_it_is_unpacked`). `vy-dev publish` säger det innan den skickar.
- **Fynd 3: rättat.** Paketet packas upp fil för fil, så att strömmen och filerna inte ligger i minnet samtidigt.
- **Fynd 4 och 5: kvar.**
