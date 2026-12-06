# Obekräftad nyckel: Arena från den publika servern

Byggagentens noteringar för grenen `obekraftad`, den 6 december 2026.

## Uppdraget

Ägaren svarade "Kör på railway som innan" på frågan om han hade en egen domän. Arena skulle alltså
gå att spela från `vy://vy-production-d83b.up.railway.app/arena`. Det går inte med reglerna i
v0.4.0: där kan ingen nyckel bekräftas i DNS, och en sida i begränsat läge får inte nå nätet.
Jag sa till ägaren att klienten behöver en ny regel och att rummen ska slås på hos Railway, och han
svarade "Fortsätt".

## Vad som är gjort

| Del | Var | Vad |
| --- | --- | --- |
| Specen | `SPEC.md` | SPEC-7.4.3 ändrad, SPEC-7.4.7 ny (eget `spec:`-commit) |
| Policyn | `vy-manifest`, `policy.rs` | `unconfirmed_grants`: `net` till egen origin är en fråga, allt annat nekat |
| Hämtningen | `vy-proto`, `fetch.rs` | en första besök utan DNS-post ger, när nyckeln står i nyckelfilen och loggen, en verifiering som inte är tillit (`Fetched::unconfirmed_key`) |
| Fönstret | `vy-shell` | frågan, svaret sparat för origin och nyckel, och knappar som bara beviljar det som får beviljas |
| Arena | `modules/arena` | rutan säger vad man gör, och sidan ber om ett rum så fort den får nätet |
| Servern | `Dockerfile` | rummen följer med under `up.railway.app` igen |
| Provbygget | `tools/windows_prov/Spela Arena via servern.cmd` | öppnar Arena från den publika servern |

Hotanalysen: `docs/reviews/hotanalys-obekraftad-nyckel.md`.

## Det jag hittade på vägen

Ett klick på en grå knapp i adressfältet beviljade capabilityn, också i begränsat läge och vad
skälet än var, och sparade ett "tillåt" för origin. Jag prövade det med ett test innan jag ändrade
något: knappen för `net` på en sida utan DNS-post gick från grå till beviljad. Det betyder att Arena
redan i v0.4.0 hade gått att spela från den publika adressen med ett klick på `net`, om rummen hade
funnits där, men genom en brist och inte en regel: samma klick beviljade vad som helst till sidor
med förfalskad signatur. Bristen är rättad här, och SPEC-7.4.3 säger nu att användaren inte kan
bevilja något i begränsat läge utom det SPEC-7.4.7 ger. Den finns kvar i v0.4.0 tills en ny version
släpps.

## Efter granskningen

Granskning 0048 fann tolv saker; vad som gjordes står i granskningssidan. Två påverkar vad ägaren
ska veta: Vy 0.4.0 kan spela Arena från den publika servern med ett klick på `net`, genom bristen,
och svaret på frågan överlever ett nytt bygge av servern bara om `VY_KEY` är satt hos Railway.

Det märks också åt andra hållet: i 0.4.0 kunde en grå knapp ge en sida på den publika servern
lagring eller urklipp för stunden, och en lokal fil vad den bad om. Nu gör klicket ingenting där.
Så har SPEC-7.4.3 alltid sagt; en sida som behöver rättigheter under utveckling körs genom `vy-dev`
på `localhost`.

## Efter pushen till main

Grenen lades på `main` den 6 december 2026 (`9abd66e`), och Railway byggde om. Sett utifrån efteråt:

- `/_vy/room/arena` svarar med statusraden: rummen finns, och sidan är signerad att nå
  `https://vy-production-d83b.up.railway.app`.
- En provspelare med `curl` kom in i ett rum, fick ett svar på sin fråga och gick: tre besvarade
  begäranden, inget rum föll.
- **Servern bytte nyckel vid bygget**: id `7d1c2d1277a28c23` före, `3637adc44aa99939` efter. `VY_KEY`
  är alltså inte satt hos Railway, och varje bygge signerar med en ny tillfällig nyckel. Svaret på
  frågan gäller nyckeln, så varje spelare frågas igen efter varje bygge. Ägaren sätter `VY_KEY` som
  `docs/notes/prep-release-deploy.md` säger; då behåller servern sin nyckel.

## Inte gjort, inte prövat

- **Släppt i v0.4.1**, på ägarens beslut den 6 december ("Släpp 4.1"; `docs/notes/v0.4.1.md`).
- **Frågan med musen** är bara prövad i tester: ett fönster utan skärm kan inte visa den och ingen
  kan svara.
- **Ingen människa har spelat Arena över nätet.**
