# WebP som bildformat

SPEC-4.1.5 har alltid tillåtit WebP, men klienten avkodade bara PNG. Nu avkodar den båda.

## Varför

En stor sida med målade bilder är mest PNG. Mätt på en sida med 365 bilder: 69,3 MB PNG (redan
nedräknade till 256 färger) blir 28,1 MB WebP i kvalitet 82, med samma mått. Hela paketet får vara
128 MB, och det som hämtas är det den som öppnar sidan väntar på.

## Vad

- `vy-render` väljer avkodare efter filens första byte: `RIFF` är WebP, allt annat prövas som PNG.
- Både den förstörande och den förlustfria sorten, med och utan alfa. En animerad WebP avvisas: en
  bild har ett utseende.
- `vy-manifest` läser måtten ur WebP-huvudet som ur PNG:ens (SPEC-8.1.2), så `vy-publish` fyller i
  dem och ett manifest med fel mått avvisas innan något avkodas.
- Samma fil ger samma pixlar överallt (SPEC-11.3.1): avkodningen är heltal, och testet jämför med vad
  libwebp 1.6.0 ger för samma filer, bit för bit (`spec_4_1_5_webp_decodes_as_its_own_library_does`).

## Beroendet `image-webp` 0.2.5

- **Vad det gör:** avkodar WebP. Det skrivs av samma projekt som `png`, som vi redan har
  (image-rs), under MIT eller Apache 2.0, och har `#![forbid(unsafe_code)]`.
- **Varför inte själv på 200 rader:** formatet är två format. Den förstörande sorten är en
  VP8-nyckelbild (aritmetisk avkodning, fyra sorters prediktion, två transformer, två
  utjämningsfilter), den förlustfria är Huffman med fyra transformer. Kratens avkodare är ett par
  tusen rader.
- **Vad det drar in:** `byteorder-lite` och `quick-error`, båda utan egna beroenden.
- **Storlek:** webbvisningens kärna växer med 159 KB (6,60 till 6,76 MB, före komprimering).

## Vad som hålls borta

Avkodaren läser en sidas egna byte, i samma process som för PNG, och får samma skydd:

- Måtten prövas mot SPEC-6.5.1 innan någon bildyta reserveras.
- Kraten reserverar plats för den förstörande bildens *egna* mått innan den jämför dem med filens. En
  liten fil hade kunnat be om 400 MB. `webp_frame` läser därför bildens mått först, och en fil där de
  skiljer sig avvisas.
- En förlustfri fil kan bära kodtabeller för var fjärde pixel i sidled och höjdled och säger själv hur
  många. En giltig fil på 1 × 1 pixel och 4,7 MB fick avkodaren att ta 685 MB, för `set_memory_limit`
  gäller inte dem (granskning 0200, fynd 4). En fil som är större än bildens egna pixlar och lite till
  avvisas därför. Det räcker inte för en stor bild: en giltig fil på 1 900 × 1 900 pixlar och 16 MB, fylld
  med sådana tabeller, tog 1 061 MB. Den håller avkodaren inte. I fönstret på Linux och Windows gör flikens
  egen process och dess minnestak det: sidan dör och inget annat. I webbvisningen är det kärnans eget
  minne. `vy-cli` har ingen flikprocess, och på macOS vaktas taket bara medan sidan laddas.
- En panik i avkodaren blir ett nej till bilden, som för PNG.
- Nattens fuzzning har fått ett mål till, `webp`.

En WebP som är avhuggen mitt i bilden kan ritas så långt den räcker. Det ändrar inget för en sida: en
resurs med fel längd eller fel SHA-256 når aldrig avkodaren (SPEC-9.4.1).
