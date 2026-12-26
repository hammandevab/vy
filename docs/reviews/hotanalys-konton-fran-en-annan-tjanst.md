# Hotanalys: konton från en annan tjänst, och mer att spara

Gäller `VY_ID_TRUST` i `vy-serve` och `vy-dev host`, och `/_vy/keep/<sida>/part`. Ingen ny import och
inget nytt i klienten: det är servern som tar emot intyg som klienten redan gör (SPEC-G.2.4).

## Vad

En sajt utan egna konton tar en annan ID-tjänsts. Den som driver sajten skriver in tjänstens värd och
publika nyckel. Sajten prövar intygen själv, sparar under ett eget nummer per konto och kopplar
webbläsare med en webbutfärdare som bara gäller där (SPEC-7.2.7). En sida får dessutom spara upp till
32 KiB per konto, i delar som ryms i den kropp servern redan läser.

## Vem kan missbruka

- **En annan sajt** som fått ett intyg och vill använda det här, eller tvärtom.
- **Den som kör sajten** och vill bli någon hos tjänsten eller hos en annan sajt.
- **Någon på nätet mellan sajten och tjänsten** som vill byta nyckeln.
- **Den som har ett konto** och vill fylla disken eller minnet, eller skriva över någon annans.
- **Den som har tagit över en webbläsare** som en gång kopplades.
- **Den som har stulit tjänstens nyckel** och hunnit koppla en webbläsare innan den byttes.

## Hur begränsas det

| Hot | Begränsning |
| --- | --- |
| Ett intyg för en annan sajt används här | Intyget gäller sajtens egen adress och en fråga som sajten gjorde, en gång |
| Sajten använder besökarens intyg hos tjänsten | Intyget gäller bara sajtens adress; identitetens nyckel lämnar aldrig klienten |
| Sajtens webbcertifikat används hos tjänsten eller någon annanstans | Det är utfärdat av `webb.<sajten>` med sajtens egen nyckel, som ingen annan litar på, och namnger ett kontonummer som bara gäller på sajter som tar tjänstens konton |
| Tjänstens webbcertifikat används här | Bara tjänstens identitetscertifikat godtas; `webb.<tjänsten>` finns inte bland utfärdarna |
| Nyckeln byts på vägen | Den hämtas aldrig. Den står i sajtens inställningar, och en rad som inte går att läsa stoppar starten i stället för att ge egna konton |
| Två tjänsters kontonummer krockar | Numret här är en SHA-256 över tjänstens värd och numret där |
| Tjänstens nyckel är stulen och har bytts, eller sajten tar en annan tjänst | Varje koppling minns tjänstens värd och nyckel. När de inte är de som står i `VY_ID_TRUST` tas den bort vid starten |
| Sajten ger konton under tjänstens namn | `register` och de andra svarar 403; med egna konton i katalogen är sajten ingen ID-tjänst alls |
| Disken fylls | 32 KiB per konto och sida, 256 MiB för sajten, räknat i hela block under samma lås som filerna skrivs; volymen delas med kontona, som därför får plats. Loggen säger när det är fullt |
| Minnet fylls av halva försändelser | Ett konto har en i taget; bara det som har kommit räknas, 32 MiB på en gång; en som stannat i fem sekunder lämnar plats. Den som är på väg får bli klar, så att två klienter inte avbryter varandra |
| En klient skriver över en annans nyare, eller två samtidigt | 412 för den som inte har sett det senaste, prövat under samma lås som filen skrivs |
| Kontot är borttaget eller har fått ett nytt lösenord hos tjänsten | **Begränsas bara av tiden**: sju dagar för ett certifikat och trettio för en kopplad webbläsare, tillsammans högst trettiosju. Kopplingen avslutas tidigare på sajtens `koppla` |

Den sista raden är ett val: alternativet är att sajten frågar tjänsten vid varje sparande, och då vet
tjänsten vem som spelar vad och när, och sajten står stilla när tjänsten gör det.

## Test som bevisar begränsningen

- `spec_7_2_7_a_site_takes_another_services_accounts` (`vy-id`): fel sajt, falsk tjänst med samma
  namn, tjänstens webbcertifikat, för gammalt certifikat, och inga egna konton.
- `spec_7_2_7_a_browser_is_paired_with_another_services_account` (`vy-id`): kopplingen, omstarten, att
  tjänsten inte godtar sajtens certifikat, att ett webbcertifikat inte kopplar något, och slutet.
- `a_site_has_one_kind_of_accounts` (`vy-id`): aldrig båda.
- `spec_7_2_7_a_site_keeps_for_another_services_accounts` (`vy-serve`): hela vägen genom servern, och
  att nyckelfilen, egna sidor och Brev är av.
- `what_is_large_is_kept_in_parts_or_not_at_all`, `who_has_not_seen_what_is_kept_does_not_write_over_it`
  och `a_site_keeps_so_much_and_no_more` (`vy-serve`): delarna, 412 och taket.
- `review_0202_finding_1_*` (`vy-id`), `review_0202_finding_2_*`, `_3_*` och `_5_*` (`vy-serve`):
  bytet av tjänst och nyckel, två samtidigt, räkningen och en försändelse per konto.
