# Granskning 0152 – ljudlistan och ljud ur paketet (ABI 1.10)

Granskat: `c560dff..21b9179`, det som hör till ABI 1.10. Jag skrev inte koden.

**Vad ändrades.** Två importer: `snd_open` gör ett ljud av en QOA-fil i paketet, `snd_scene` lämnar sidans hela
ljudläge. Fönstret blandar listan med plats, väggar, slingor och eko. `vy_sdk::sound` gör musik, bussar och rum
ovanpå. Nytt är också sidan `ljud`, ljudfacit i konformansen, Ctrl+Skift+M och listan i webbvisningen.

**Spec-id som berörs.** Bilaga M (alla), SPEC-11.3.15. Bilaga F och `docs/SPEC-fryst.txt` är orörda.

**Risk.** En sida kan få ljudtråden att ta en hel kärna och hålla blandarens lås. Ingen väg till panik,
överspill, läsning utanför gränser eller högre ljud än taket hittades.

**Fynd, efter allvar.**

1. **En sida kan kosta 99 % av en kärna; anteckningen säger högst 28 %.** Taket på åtta uppslag per 5 ms
   (`stage.rs:868`) ser bara röstens plats (`qoa.rs:202`), inte hoppet till slingans början (`qoa.rs:275`), som avkodar
   upp till 255 block. Kört: 64 nya röster per bildruta gav 99 %, och 30 % av blocken tog över 5 ms.
2. **Två röda tester i `vy-cli`.** `raster_tests.rs:83` laddar varje modul utan resurser, och `ljud` svarar −20.
   `spec_12_3_1_codebase_tokens`: `vy-shell` med specen är 401 263 tokens, taket är 400 000. Båda körda om för sig.
3. **SDK-guidens exempel ritar inget före första trycket.** `docs/SDK.md:482` har `bord.send()?`, som svarar `Gesture` och
   avbryter resten av framen. Läst; `modules/ljud` fångar felet och visar rätt sätt.
4. **Musik efter en låt med `.once()` byter fel** (`sound.rs:667`–`705`). Nästa låt börjar genast, men `Desk` tror att den
   börjar på taktstrecket. Kört: bytet därefter kom vid 8 260 ms, taktstrecket låg vid 8 320. `playing()` är sant för evigt.
5. **Ett skott kan höras två gånger** (`sound.rs:454`). Det som trängs ut över 256 röster och får plats igen börjar om. Kört:
   ett skott vid 0 ms hördes också vid 500 ms.
6. **Specen är oklar när `until` eller `at` är lika med `loop_to`.** SPEC-M.3.4 läses som att rösten hoppar och aldrig når
   dit; koden slutar där (kört). Skriv ut det innan bilagan fryses.
7. **Röster som väntar i ring håller ljudutgången öppen** (`stage.rs:577`), fast de aldrig hörs. Kört: upptagen efter 60 s.
8. **Webbvisningen säger "Sidan hörs" om en tyst lista** (`webb-prov/src/lib.rs:884`); fönstret gör det inte. Läst.
9. **`tools/ljud/qoa.py` slår inte runt i 32 bitar** (rad 147), som SPEC-M.2.3 kräver. Bara filer av skräpbyte skiljer.
10. **Luckor i testerna.** 8 av 16 mutationer överlevde. Viktigast: ekot bortom `far` (`stage.rs:331`), nedvridningen vid flikbyte
    (`stage.rs:536`), skotten som ska kastas före trycket (`sound.rs:468`) och summan som slår runt.

**Bevis.**

- 4 541 slumpade rundor med överspillskontroll: högsta prov 16 384. Utan tystning är bitarna lika hur blandningen än tas;
  efter en tystning kan rösterna ligga upp till 5 ms före, som koden själv säger.
- QOA: 18 filer i en och två kanaler lika mellan Python och klienten; de nio i en kanal lika också i SDK:t.
- `vy-audio` 51 av 51 före mitt eget prov. `spec_trace.py` 454 av 454. Ljudfacit i hörlurar stämmer.
- **Inte kört:** Windows, macOS, webbvisningens tester, `vy-ipc`, `vy-runtime` och `vy-shell` för sig. De är lästa, och
  `vy-shell`s ljudspärrar prövas av `shell_lock_tests` i `vy-cli`, som var gröna i den pågående körningen.
- **Störning:** min första kopiering fyllde disken 00:04 UTC. Åtta tester i `vy-dev` föll då; körningen måste göras om.

**Nya beroenden.** Inga paket. Örats tabell kommer ur SADIE II (Apache 2.0), och licensen följer med releasen.

**Hotbild.** Prövningen i fönstret håller: fält, tryck, resurs och kvot prövas om. Hotanalysens rad om arbetets tak
stämmer inte förrän fynd 1 är rättat.

**Rekommendation.** Inte merge än. Rätta 1–4, avgör 6 före frysningen och kör `vy-dev` igen. Resten kan vänta.

**Efter granskningen** (skrivet av den som skrev koden, inte prövat av granskaren). Alla tio fynden är åtgärdade.
Fynd 1: hoppet till slingans början räknas mot samma tak, och slingor förbereds i förväg. Granskarens fall kostar nu 27 %
av en kärna, och `spec_11_3_15_a_block_looks_up_few_far_places` räknar det som avkodas. Fynd 2: `vy-pad` är en egen låda, och
ett ljud som saknas är tyst. Fynd 6: SPEC-M.3.4 och SPEC-M.3.5 säger nu vad som gäller. Fynd 10: de fyra luckorna är täckta, och
mutationerna är körda om med rött test. Faktorn för en redan hörd röst och högst fyra
listor på väg ut har fortfarande inget eget test. Provet av flikbytet hittade ett fel till: en lista långt över taket
vreds inte ned nog, så att nästa flik började för svagt. Det är rättat.
