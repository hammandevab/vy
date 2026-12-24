# Hotanalys: paketets egna filer (ABI 1.9, `res_read`)

Bilaga L.32. En ny import, `res_read` (nr 79), och ingen ny opkod.

## Vad

En sida läser ur en av paketets rådatafiler: vilken fil, från vilken byte, vart i sitt eget minne och
högst hur mycket. Paketet har fått bära rådata sedan 1.0 (SPEC-4.1.5), men ingen import har kunnat
läsa den. Figurer, banor och ljud har därför legat i modulen, som är högst 8 MB och kompileras i sin
helhet. Filerna är signerade som resten av paketet: manifestet har varje fils SHA-256, och klienten har
prövat den innan sidan startar (SPEC-9.4.1).

## Vem kan missbruka

- **En sida som vill läsa något som inte är dess eget.** Ett nummer utanför paketet, en byte utanför
  filen, eller modulens egna byte.
- **En sida som vill få klienten att skriva utanför sidans minne.** `dst_ptr` och `max` kan vara
  negativa, stora eller peka förbi minnets slut.
- **En sida som vill göra klienten långsam.** Den kan läsa samma fil om och om igen.
- **En sida som vill ta mer minne.** Filerna ligger redan i flikens process medan sidan lever.
- **En sida som vill känna igen klienten eller användaren.** Svaret kan inte bero på något utom paketet.

## Hur begränsas det

- **Bara paketets egna rådatafiler.** Numret prövas mot paketets resurser, 0 (modulen) nekas, och en
  bild eller ett typsnitt nekas också: klienten släpper en bilds byte när den är avkodad, så svaret
  skulle annars bero på vad sidan har ritat (SPEC-L.32.2).
- **Varje tal prövas** innan något kopieras: `at` mot filens storlek, och byten i modulens minne mot
  dess gräns som för varje annan import som skriver dit.
- **Varje byte kostar** 1 ns logisk tid, som är mer än kopian tar, och räknas mot framens budget
  (SPEC-5.3.3). En frame hinner högst 8 MB.
- **Inget nytt minne i klienten.** Filerna räknas i paketets 128 MB (SPEC-4.1.5), och det sidan läser
  hamnar i dess eget minne, som har sitt tak (SPEC-8.1.3).
- **Ingen capability behövs** (princip 4): sidan får ingenting den inte redan hade kunnat bära i sin
  modul. Inget nät, ingen disk och inget om användaren.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Ordningen av vägranden, numret, byten och minnet | `spec_l_32_2_*` i vy-runtime |
| En bild och modulen går inte att läsa, varken före eller efter att bilden är ritad | `spec_l_32_2_*` i vy-runtime |
| Det som kopieras är filens byte, och `max = 0` säger hur mycket som är kvar | `spec_l_32_1_*` i vy-runtime |
| Kostnaden | `spec_l_32_3_*` i vy-runtime |
| Äldre sidor får inte importen | `spec_4_3_4_*` i vy-runtime |
