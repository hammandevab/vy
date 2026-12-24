# PR #131 – Böjda figurer billigare för sidan

Granskat: `ae8221c` mot `github/grafik-insidor`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Verktygslådan för sidor (SDK:t) lägger nu en led i taget i det den skickar, i stället för ett tal i taget.
Däcket byggs dessutom för fart i stället för litenhet. Klienten är orörd.

**Spec-id som berörs.** Inga ändrade. SPEC-L.2.2 säger vilka byte sidan ska skicka, och de är desamma.

**Risk.** Skickar SDK:t fel byte blir figurerna förvridna eller nekas av klienten.

## Ger det billigare sättet samma bild?

Ja.

| Prov | Resultat |
| --- | --- |
| Byten | Samma tal i samma ordning. Jag vände byteordningen, och SDK:ts test `spec_l_2_2_*` föll |
| Bilden | Däckets två guldbilder är orörda i PR:en, och CI ritar dem med 0,000 % avvikelse |

## Fynd

**Rättas före merge.** Inga.

**Kan vänta**

1. **Däcket är 39 KB större, och kod kostar tid att öppna** (`modules/dacket/Cargo.toml`, SPEC-13.1.4). Modulen gick från
   5 924 167 till 5 962 999 byte i CI. Med de 2–3 ms per KB som CLAUDE.md anger blir den första öppningen omkring 0,1 s längre
   (räknat). Den budgeten är redan bruten för Däcket, långt mer än så. Det är rätt val för ett spel som annars spräcker sin
   räknetid, men skriv det i PR-texten, som bara nämner storleken.

**Bevis.** CI är grön. Inga guldbilder ändrades.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad.

**Inte prövat.** Siffrorna för räknetid, 173 000 enheter per figur i stället för 285 000. Provscenen med 40 figurer är inte
incheckad, så ingen annan kan köra om den. PR-texten säger också att 45 figurer fortfarande kostar 117 % av budgeten.

**Rekommendation.** Merge.
