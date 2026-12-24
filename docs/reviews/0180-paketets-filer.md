# PR #141 – En sida kan läsa sina egna filer (`res_read`, ABI 1.9)

Granskat: `1c9ef7a` mot `github/guide-spel`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Ett paket kan bära filer med rådata, och nu kan sidan läsa dem med `res_read` och `vy_sdk::res`. Ängen
läser sina figurer så, och modulen gick från 2,3 MB till 237 KB.

**Spec-id som berörs.** Nya: SPEC-L.32.1–L.32.3. Inget fryst är rört.

**Risk.** Att en sida når något som inte är dess eget, skriver utanför sitt minne eller får klienten att kopiera gratis.
Jag hittade ingen väg till något av det.

## Vad kommer sidan åt?

Bara filer som manifestet kallar rådata. Vilka det är avgörs på ett ställe (`Resource::declared`, `image.rs:232`), och
alla vägar in använder det: fönstret, `vy-cli`, `vy-publish`, `vy-bygg` och webbvisningen. En bilds byte går inte att läsa,
varken före eller efter att den ritats. Varje kopierad byte betalas, och den som läser mer än en frame rymmer stoppas som
av vilket annat arbete som helst.

## Fynd

**Rättas före merge.** Inga.

**Bör rättas på toppen**

1. **Fem texter säger fortfarande 32 MB**, fast taket är 128 MB sedan #146: `docs/3d-lager/SPEL.md:46`,
   `docs/EXEMPEL.md:1628`, `hotanalys-paketets-filer.md:32` och kommentarerna i `vy-sdk/src/res.rs:4` och
   `vy-runtime/src/host.rs:3475`. Den som följer guiden tror att spelet inte ryms.

**Kan vänta**

2. **En gammal sida kan sluta visa en bild.** En PNG som manifestet kallar `application/octet-stream` gick att rita förut,
   för klienten tittade bara på innehållet. Nu nekas den med `E_RESOURCE`, också för en sida för ABI 1.0. Det stämmer med
   specen ("fel typ"), och Vy:s egna verktyg sätter typen efter filens ändelse. Jag vet ingen sådan sida. Nämn det i
   noteringen till släppet. Jag har läst detta i koden, inte provat det.

**Bevis.** CI är grön. Jag tog bort prövningen av negativ längd, och betalningen för varje byte. Båda felen fångades
(`spec_l_32_2_*` och `spec_l_32_3_*`). Ängens guldbilder är desamma; fallen körs fem bilder längre, för att sidan läser fem
filer.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-paketets-filer.md`. Den stämmer med koden, utom talet i fynd 1.

**Inte prövat.** Ängen i ett riktigt fönster. Webbvisningens del har jag bara läst.

**Rekommendation.** Merge.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat** i alla fem texterna. **Fynd 2: kvar**, till noteringen för nästa släpp.
