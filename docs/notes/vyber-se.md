# Sajten på www.vyber.se

Ägaren gav sajten sin egen domän den 16 och 17 december 2026. Den publika servern svarar nu på
`www.vyber.se`. Railways namn `vy-production-d83b.up.railway.app` pekar på samma tjänst.

## Vad som är satt

**Hos Simply**, där domänen ligger:
- en CNAME-post för `www` mot Railways mål;
- en TXT-post `_vy.www` med `v=vy1; k=<utgivarens nyckel>`. Nyckeln står i
  `https://www.vyber.se/.well-known/vy-key` (SPEC-7.4.5).

Med posten är utgivaren bekräftad, och VyberWeb kör sajtens sidor i fullt läge, inte i begränsat
(SPEC-7.4.3). Själva `vyber.se` pekar inte på servern: Simply kan inte göra en CNAME-post på
domänens rot.

**Hos Railway:**
- `VY_KEY` ger utgivarens nyckel, så att den är densamma vid varje bygge. Utan den skulle
  TXT-posten sluta stämma vid nästa bygge.
- `VY_HOST_NAME=www.vyber.se` är värden i sajtens `vy://`-länkar och namnet ID-tjänsten signerar
  med.
- `VY_SITE_ORIGIN=https://www.vyber.se` är den origin sidorna signeras för, så att Arena, Tassar
  och Brev når sin server där (Dockerfile, `tools/publish_site.sh`).

**I GitHub:** repots secret `VY_KEY` har samma värde, för releaserna (`release.yml`).

## Vad det betyder

- **Provbygget** öppnar sidorna på `vy://www.vyber.se/…`, och `VY_ID_SERVICE` är `www.vyber.se`.
- **En sida hämtad från Railways namn** är signerad för `https://www.vyber.se`, så den når inte sin
  server därifrån. Gamla länkar och provbyggen från före bytet slutar alltså fungera mot servern.
- **ID-tjänsten** signerar som `www.vyber.se`. Kontona och tjänstens nyckel ligger kvar på
  volymen. En klient som loggade in mot det gamla namnet loggar ut och in igen med tjänsten
  `www.vyber.se`, med samma namn och lösenord.
