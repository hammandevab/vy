**Vilken handbok ska du ha?** Det finns två, och de har samma delar i samma ordning.

- **BYGGHANDBOK.md** har det som är låst (ABI 1.0–1.5). En sida för ABI 1.0–1.4 går att visa i den
  senaste släppta VyberWeb, v0.7.0, och 1.5 från v0.8.0, som inte är släppt än. Att publicera på
  vyber.se går när det är påslaget (del 1).
- **Den här** har dessutom det som är under arbete (ABI 1.6–1.10): figurer med skelett, många saker i
  en ritning, vatten, väder och tecknat ljus, handkontroll, ljud med plats och musik i lager. Välj den när
  sidan ska ligga på en egen sajt (del 12). Där visas den i en vanlig webbläsare vad den än är byggd för.
  Del 13 är registret över allt en 3D-scen kan ha, och del 14 visar hur det blir ett spel.

Två saker följer med det nyaste:

- **Det kan ändras.** En sida som använder något som är under arbete byggs mot en bestämd Vy: SDK:t i
  `Cargo.toml` (`rev = "…"`) och verktygen i `Dockerfile` (`ARG VY=…`) är samma commit, och byts på en
  gång. Den här handboken gäller den commit den ligger på.
- **En släppt VyberWeb visar bara sidans reservtext**, tills versionen är låst och släppt. Provbygget av
  VyberWeb för Windows, som byggs varje gång något ändras, visar den.
