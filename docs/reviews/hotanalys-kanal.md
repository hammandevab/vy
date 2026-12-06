# Hotanalys: kanalen (`chan_open`, `chan_send`, `chan_recv`, `chan_close`, en senare minor-version)

> **Väntar till en senare minor-version.** Den 6 december 2026 bestämdes att ABI 1.2 bara
> får muslåsningen (`docs/reviews/hotanalys-muslasning.md`, `SPEC.md` bilaga E): Arena som
> spel i förstaperson behöver den, men inte kanalen. Numren nedan (import 38–41, händelse 21)
> är därför inte kanalens: import 38 är `pointer_lock`. Kanalen får nya nummer i den bilaga
> där den till slut kommer, och den här analysen skrivs om då.

Skriven av byggagenten före någon kod, som CLAUDE.md kräver för en ny ABI-import. Ägaren sa den
5 december 2026 ja till att ABI 1.2 byggs. Ingen normativ text finns än: det som står här är vad
bilaga E ska säga, och testerna som nämns sist är inte skrivna. De kommer som ignorerade tester
i samma commit som bilagan.

Bakgrunden är `docs/multiplayer/README.md`. I dag når en sida nätet bara genom `fetch_begin`: en
fråga och ett svar. Arena frågar därför sin server om läget så ofta svaren hinner komma. Med en
kanal kan servern säga till när något händer.

## Vad

Fyra importer och en händelse, alla under den capability som redan finns, `net`:

| Nr | Import | Vad den gör |
| --- | --- | --- |
| 38 | `chan_open(url_ptr: i32, url_len: i32) -> i32` | öppnar en kanal mot en adress som `fetch_begin` skulle få nå; svaret är kanalens nummer |
| 39 | `chan_send(chan: i32, ptr: i32, len: i32) -> i32` | lägger ett meddelande i kö till servern |
| 40 | `chan_recv(chan: i32, dst_ptr: i32, max: i32) -> i32` | kopierar det äldsta mottagna meddelandet till sidan; 0 när inget väntar |
| 41 | `chan_close(chan: i32) -> i32` | stänger kanalen |

Händelsen `CHAN` (typ 21) säger att kanalen är öppen, att meddelanden väntar, eller att den är
stängd och varför.

Ett meddelande är byte, 1 till 65 536 stycken, och kommer fram helt eller inte alls. Vad byten
betyder är sidans och serverns sak.

Under ytan är kanalen en WebSocket (RFC 6455) över samma TLS som `fetch_begin` använder. Av
WebSocket används det minsta: binära meddelanden, inga tillägg (ingen komprimering), inget
underprotokoll. Klienten svarar själv på ping och sköter stängningen. Anslutningen görs av
huvudprocessen; flikprocessen har inget nät (SPEC-9.1.3) och får och lämnar meddelanden genom
huvudprocessen.

Det nya som kommer in i sandboxen: byte från sidans egen server, när servern vill. Det nya som
går ut: byte till samma server, när sidan vill. Båda fanns redan, ett anrop i taget. Det som är
nytt på riktigt är att **en anslutning lever kvar**, och att **servern bestämmer när** något
kommer.

## Vem kan missbruka

1. **En sida som vill nå något den inte får.** En annan origin än dem i manifestet, användarens
   egen dator eller hemmanät (skrivare, router, en utvecklingsserver), eller en tjänst som inte
   talar HTTP alls (en databas, en e-postserver) dit sidan försöker skicka byte den själv valt.
2. **En sida som vill veta när användaren är kvar.** `fetch_begin` kräver att sidans kod körs, och
   en dold flik får ingen processortid (SPEC-9.3.1). En anslutning som bara står öppen berättar
   ändå för servern att fliken finns kvar, sekund för sekund, också när användaren har gått
   vidare till något annat.
3. **En sida som vill få klienten att arbeta eller minnas för mycket.** Hundratals kanaler,
   meddelanden utan slut till servern, eller att aldrig läsa det servern skickar.
4. **En server som vill få klienten att arbeta eller minnas för mycket.** Meddelanden fortare än
   sidan läser, ett meddelande på flera gigabyte, ett meddelande i oändligt många delar, ping
   utan uppehåll, en anslutning som aldrig blir klar med sin inledning.
5. **En server som vill väcka en dold flik.** Varje meddelande som levererades som en händelse
   vore processortid åt en sida som inte syns.
6. **Någon på vägen mellan klient och server**, som läser eller ändrar meddelanden, eller en
   mellanserver som blandar ihop kanalens byte med vanliga HTTP-svar.
7. **En övertagen flikprocess**, som skriver vilka kanalnummer, längder och adresser som helst
   till huvudprocessen, förbi kontrollerna i importerna.
8. **En sida i begränsat läge**, eller en sida vars `net` användaren har dragit in.
9. **Olika utfall i olika körningar.** Nätet är inte deterministiskt (princip 5), och ett
   konformansfall har ingen server.
10. **Den som läser klientens logg eller ser dess fönster**: stängningsorsaker och adresser som
    servern väljer och klienten visar.

## Hur begränsas det

1. **Samma dörr som `fetch_begin`, och ett protokoll som bara en villig server svarar på.**
   `chan_open` tar en `https://`-adress (eller `http://` till den egna datorn, som SPEC-7.1.3)
   och prövar den som `fetch_begin` gör: en origin utanför manifestets `net`-lista ger
   `E_ORIGIN` utan att något skickas (SPEC-5.2.8), och anslutningen prövas mot adressklasserna i
   SPEC-9.5.3, så att en sida från nätet inte når loopback eller ett privat nät. Inledningen är
   en HTTP-begäran som servern måste besvara med rätt uträknat värde (RFC 6455 §4); en tjänst
   som inte är en WebSocket-server gör inte det, och då öppnas ingen kanal och inga av sidans
   byte skickas. Omdirigeringar följs inte: allt annat än `101` är ett misslyckande. Byten från
   klienten maskeras som protokollet kräver, så att en mellanserver inte kan ta dem för en
   HTTP-begäran. Inledningen bär sidans origin i `Origin`, så att en server kan välja vilka
   sidor den talar med.
2. **En dold flik har ingen kanal.** När fliken har varit dold i 30 sekunder stänger klienten
   dess kanaler (orsak "dold"), och sidan får veta det när den visas igen. Under de 30
   sekunderna läser klienten inte ur anslutningen åt sidan (punkt 5). En sida som vill vara
   kvar längre än så behöver `persist_frame`, som användaren ser och kan dra in. Kanalerna
   stängs också när fliken stängs, laddas om eller navigerar, och när `net` dras in.
3. **Tak hos sidan.** Högst 4 kanaler per flik (`E_RATE` för en femte); de räknas inte ihop med
   de 64 anropen. Ett meddelande är högst 65 536 byte (`E_ARG` för ett längre, och för ett
   tomt). Kön till servern rymmer 1 MiB per kanal; är den full svarar `chan_send` `E_RATE` och
   inget läggs till. Varje byte i båda riktningarna räknas mot flikens 256 MB per minut
   (SPEC-9.3.1); när de är slut stängs kanalen (orsak "takt"). `chan_send` och `chan_recv`
   kostar bränsle per byte som `fetch_read`.
4. **Tak mot servern.** Det servern har skickat och sidan inte har läst ligger i en kö om
   högst 1 MiB per kanal. När kön är full slutar klienten läsa ur anslutningen; då fylls
   serverns sändbuffert, och den som skickar för fort märker det själv. Inget kastas och inget
   minne växer. Ett meddelande över 65 536 byte, i en del eller flera, stänger kanalen (orsak
   "protokoll") innan det har lästs in: längden står först i varje del, och summan räknas. Text,
   tillägg och okända delar stänger den på samma sätt. Ping besvaras högst tio gånger i
   sekunden; fler stänger kanalen. Inledningen ska vara klar på 10 sekunder och dess svar får
   vara högst 8 KiB.
5. **Servern väcker ingen.** Ett meddelande ger högst en väntande `CHAN`-händelse per kanal:
   "meddelanden väntar" levereras en gång, och nästa först när sidan har tömt kön och något
   nytt har kommit. Till en dold flik levereras ingen händelse alls; den får "meddelanden
   väntar" när den visas, om kanalen då finns kvar (punkt 2). En sida som begär frames läser
   kanalen i `vy_frame`, inom sin vanliga budget.
6. **TLS som för allt annat**, med samma rotcertifikat och samma krav som `fetch_begin`
   (SPEC-7.1.3). Inget i kanalen litar på en mellanserver: ett svar på inledningen som inte är
   exakt det väntade öppnar ingen kanal.
7. **Huvudprocessen litar inte på fliken.** Den håller själv räkningen: vilka kanaler fliken
   har, deras tak och köer, och origin-kontrollen görs i huvudprocessen mot det manifest den
   själv läste, inte mot vad flikprocessen säger. Ett kanalnummer som inte är flikens ger
   `E_ARG` och inget annat.
8. **Utan `net`, ingen kanal.** `chan_open` utan beviljad `net` ger `E_DENIED` (SPEC-5.3.1), i
   begränsat läge alltid (SPEC-7.4.3). Dras `net` in stängs flikens kanaler direkt (orsak
   "indragen").
9. **Nätet är indata.** I headless- och konformansläge finns inget nät: `chan_open` svarar
   `E_DENIED` om inte fallet har en inspelad kanal, och då kommer dess meddelanden som
   händelser i den ordning och vid de frames fallet säger, som `fetch_done` gör i dag. Samma
   fall ger samma display list (princip 5).
10. **Orsaken är ett tal.** `CHAN` bär en orsak ur en fast lista (stängd av sidan, av servern,
    nätfel, protokoll, takt, dold, indragen). Text som servern skickar med sin stängning läses
    inte, loggas inte och visas inte.

## Det som inte begränsas

- **Servern kan se att användaren är kvar medan fliken syns**, och i högst 30 sekunder efter att
  den har dolts. Det kan den i dag också, med anrop i tät följd; kanalen gör det billigare.
- **En sida kan skicka vad den vill till sin egen server.** Så är det med `fetch_begin`.
- **Tidsmönster.** När meddelanden kommer och går syns för den som ser trafiken, som för allt
  annat över TLS.

## Test som bevisar begränsningen

Testerna är inte skrivna. Namnen är de som bilaga E:s meningar ska bäras av.

| Hot | Test |
| --- | --- |
| 1 origin, adressklass | `spec_e_chan_open_follows_the_net_list_and_the_address_classes` |
| 1 en tjänst som inte är en WebSocket-server, omdirigering | `spec_e_a_server_that_does_not_answer_the_opening_gets_no_bytes_of_the_page_s` |
| 1 maskering och `Origin` | `spec_e_the_opening_and_the_frames_are_as_the_protocol_says` |
| 2 dold flik, stängd flik, navigering | `spec_e_a_hidden_tab_s_channels_are_closed_after_thirty_seconds`, `spec_e_channels_end_with_their_page` |
| 3 antal, längd, kö, takt | `spec_e_a_page_has_four_channels_and_a_megabyte_in_each_queue` |
| 4 kö mot servern, för långt meddelande, delar, text, ping, långsam inledning | `spec_e_a_server_that_sends_too_fast_is_not_read`, `spec_e_a_server_that_breaks_the_protocol_loses_the_channel` |
| 5 händelser | `spec_e_one_event_says_that_messages_wait`, `spec_e_no_event_reaches_a_hidden_tab` |
| 7 övertagen flikprocess | `spec_e_the_main_process_counts_for_itself` |
| 8 utan `net`, indragen | `spec_e_no_net_no_channel` |
| 9 headless | `spec_e_a_recorded_channel_plays_the_same_every_time` |
| 10 orsaken | `spec_e_a_closing_carries_a_number_and_no_text` |

## Nya beroenden

Inga nya paket. WebSocket-delen skrivs i `vy-proto`: inledningen, delarna och maskeringen är
omkring 300 rader, och det enda de behöver utöver det som finns är SHA-1 (i `ring`, som redan är
med) och base64 (redan med). TLS görs med `rustls`, som `ureq` redan drar in; `vy-proto` får
det som direkt beroende, eftersom `ureq` inte lämnar ut en anslutning efter inledningen. Ett
färdigt WebSocket-paket vore mer kod än vi använder, med tillägg vi just har valt bort.

Servern (`vy-serve`) behöver ett eget HTTP-lager för att hålla sådana anslutningar: det som
`vendor/tiny_http/VY.md` redan säger ska ersätta kopian. Det är en del av samma arbete men
ingen del av ABI:t.
