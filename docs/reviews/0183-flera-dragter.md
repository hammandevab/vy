# PR #144 – En skara, flera dräkter (`Crowd::draw_as`)

Granskat: `998ec48` mot `github/malade-bilder`. Jag skrev inte koden.

**Vad ändrades.** SDK:t kan rita en figur ur en skara med en annan bild än den figuren lästes med. Samma kropp räcker då till
flera utseenden, och kostar bara bilden. `draw` anropar den nya funktionen med figurens egen bild och ger samma lista som
förut.

**Spec-id som berörs.** Inga. ABI:t och klienten är inte ändrade.

**Risk.** Liten: bara den som bygger en sida märker ett fel. En del som inte har någon bild får ingen i den nya dräkten
heller, och det är prövat. Ett bildnummer som inte finns nekas av klienten med `E_RESOURCE`, som för varje annan yta.

**Fynd.** Inga.

**Bevis.** CI är grön. Testet `one_of_a_crowd_wears_another_coat` ritar samma kropp i två dräkter och jämför bildnumren del
för del. Jag har läst det och inte kört det. Guiden säger en mening om funktionen, och den stämmer.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad.

**Inte prövat.** En sida som använder funktionen; ingen i repot gör det.

**Rekommendation.** Merge.
