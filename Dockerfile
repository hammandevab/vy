# syntax=docker/dockerfile:1
# vy-serve som statisk musl-binär med alla referenssidor som signerade paket
# och en förhandsvisning per sida (tools/publish_site.sh, samma steg lokalt).
#
#   docker build -t vy-serve .
#   docker run -p 8080:8080 -e VY_HOST_NAME=localhost:8080 vy-serve
#
# Signeringsnyckel: byggargumentet VY_KEY är utgivarnyckelns 32-byte frö som
# 64 hextecken (`od -An -v -tx1 dev.key | tr -d ' \n'` ur filen som
# `vy-publish keygen --out dev.key` skriver). Railway skickar tjänstens
# variabler som byggargument; lokalt:
#   docker build --build-arg VY_KEY=$(od -An -v -tx1 dev.key | tr -d ' \n') .
# Saknas det skapas en tillfällig nyckel för bygget, och klienter pinnar då en
# ny nyckel per bygge. Fröet skrivs till en temporär fil och raderas i samma
# RUN-steg i byggstadiet; bara dev.key.pub följer med i bilden.

FROM rust:1.97-slim-bookworm AS build
# clang och llvm (llvm-ar) ur bildens egen Debian, bara i byggstadiet: zstd-sys
# kompilerar zstd:s C för wasm32 i webbvisningens kärna (docs/webb/W2.md).
RUN apt-get update \
    && apt-get install -y --no-install-recommends musl-tools clang llvm \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
# rust-toolchain.toml pekar ut exakt 1.97.0; installera den verktygskedjan
# (rustup show gör det) INNAN targets läggs till, annars hamnar musl-targetet
# på bildens standardkedja och saknas när cargo byter till den pinnade.
COPY rust-toolchain.toml ./
RUN rustup toolchain install 1.97.0 --profile minimal --component rustfmt --component clippy \
    && rustup target add --toolchain 1.97.0 x86_64-unknown-linux-musl wasm32-unknown-unknown \
    && rustup target list --toolchain 1.97.0 --installed
COPY . .
ENV CC_x86_64_unknown_linux_musl=musl-gcc CARGO_NET_RETRY=10 CARGO_BUILD_JOBS=4
# Diagnostik i loggen om något steg faller: vilken kedja och vilka targets som används.
RUN rustup show && cargo --version && rustc --print sysroot && ls "$(rustc --print sysroot)/lib/rustlib"
# Servern som statisk binär; publiceringsverktygen körs bara här i bygget.
RUN cargo build --release --locked --target x86_64-unknown-linux-musl -p vy-serve
RUN cargo build --release --locked -p vy-cli -p vy-publish
# Webbvisningens kärna (docs/webb/W2.md, tools/webb-prov): klientens regler och
# vy-render för wasm32, som /webb/<sida> kör i webbläsaren. Ett eget steg som
# fäller bygget om kärnan inte blir till, så att en ny bild aldrig serverar
# sajten utan /webb/ (publish_site.sh vägrar också med VY_SITE_WEBB=1).
RUN cd tools/webb-prov \
    && command -v clang && command -v llvm-ar && clang --version | head -1 \
    && CC_wasm32_unknown_unknown=clang AR_wasm32_unknown_unknown=llvm-ar CARGO_TARGET_DIR=/src/target \
       cargo build --release --locked --target wasm32-unknown-unknown \
    && test -s /src/target/wasm32-unknown-unknown/release/vy_webb_prov.wasm
ARG VY_KEY=
# Sajtens origin, för sidor som talar med sin egen server (Arena): en sida får inte veta
# var den hämtades, så origin skrivs in när paketet signeras (tools/publish_site.sh).
# Railway ger tjänstens publika värdnamn som RAILWAY_PUBLIC_DOMAIN också till bygget;
# VY_SITE_ORIGIN, om den är satt, gäller före (en egen domän sätts där, med https://).
# Bygget skriver vilken origin det blev, och servern visar den på /_vy/room/<sida>.
#
# Rum (docs/multiplayer/README.md) följer med när sajten har en adress. Under up.railway.app
# kan ingen nyckel bekräftas i DNS, och en sida därifrån når sina rum först när användaren
# har svarat ja på klientens fråga (SPEC-7.4.7; en klient före regeln frågar inte). Utan
# någon adress alls vet bygget inte var sajten hamnar, och rummen lämnas utanför. För att
# prova dem i en bild på den egna datorn:
# `docker build --build-arg VY_SITE_ORIGIN=http://localhost:8080 .` och
# `docker run -p 8080:8080`.
ARG VY_SITE_ORIGIN=
ARG RAILWAY_PUBLIC_DOMAIN=
# Sajten har varje utkast vars ABI en släppt klient har (tools/publish_site.sh):
# sedan v0.4.0 också sidorna för ABI 1.1. En äldre klient (v0.3.x) avvisar en
# sådan sidas modul innan något körs, för importerna den inte har (SPEC-5.2),
# och visar sidans reservtext (SPEC-8.3.1). Arena, som ritar med ljus och glas
# (ABI 1.5), låg här före sin release fram till v0.8.0, och igen fram till
# v0.9.0, med skugga i vrår, relief och bildens färg (ABI 1.6). En sida som ska
# ligga här före sin release namnges i VY_SITE_AHEAD (docs/RELEASING.md); i dag
# är det ingen. Kullens och Brevs manifest har fält som v0.7.0 inte känner
# (`touch`, `messaging`): den säger att manifestet är ogiltigt (SPEC-4.3.3) och
# visar inte reservtexten. Brev (ABI 1.8, SPEC bilaga J och K) har reläet under sajtens
# egen origin (docs/brev/README.md, beslut 20, ändrat av ägaren den 16 december
# 2026).
RUN set -eu; \
    key=""; \
    if [ -n "$VY_KEY" ]; then \
        umask 077; mkdir -p /tmp/key; printf '%s\n' "$VY_KEY" > /tmp/key/dev.key; \
        key=/tmp/key/dev.key; \
    fi; \
    origin="${VY_SITE_ORIGIN:-${RAILWAY_PUBLIC_DOMAIN:+https://$RAILWAY_PUBLIC_DOMAIN}}"; \
    case "$origin" in "") rooms=0 ;; *) rooms=1 ;; esac; \
    if [ -n "$origin" ]; then \
        echo "site origin: $origin"; \
    else \
        echo "site origin: none given (VY_SITE_ORIGIN, RAILWAY_PUBLIC_DOMAIN). A page with a server of its own is signed for http://localhost:8080 and reaches nothing from this site."; \
    fi; \
    if [ "$rooms" = 0 ]; then \
        echo "rooms: left out. With no address given no page can reach them; with the site's address in VY_SITE_ORIGIN, or RAILWAY_PUBLIC_DOMAIN, they are published."; \
    fi; \
    VY_SITE_ORIGIN="$origin" VY_SITE_ROOMS="$rooms" VY_SITE_WEBB=1 tools/publish_site.sh /srv $key; \
    rm -rf /tmp/key; \
    test -s /srv/webb/vy-webb.wasm; \
    cp sajt/flagships.json /srv/; cp sajt/*.webp /srv/previews/; \
    cp "conformance/golden/brev2-800x600@1-skriv.png" /srv/previews/brev.png

FROM scratch
COPY --from=build /src/target/x86_64-unknown-linux-musl/release/vy-serve /vy-serve
COPY --from=build /srv /srv
# Sajten är också en ID-tjänst (docs/identitet/README.md) med kontona och tjänstens
# nyckel i /data/id. Utan en volym på /data vore katalogen ny vid varje ny bild: kontona
# borta, en ny nyckel och alla namn lediga. På Railway är sajten därför ID-tjänst först
# när en volym är monterad som rymmer katalogen (servern läser RAILWAY_VOLUME_MOUNT_PATH):
# lägg till en volym med monteringsvägen /data.
# Brevs relä (/_vy/brev/) är på i bilden: kuverten ligger bredvid kontona i
# /data/id, och utan en monterad volym svarar reläet 404 som ID-tjänsten
# (docs/brev/README.md, beslut 20). vy-serve har det av utan variabeln.
# Webbvisningens inloggning (docs/identitet/README.md, "I webbläsaren"): servern gör
# webbutfärdarens nyckel själv i /data/id, om inte VY_WEBB_ISSUER_KEY är satt hos Railway.
# Användares sidor (docs/bygg/README.md, "I webbläsaren"): VY_SIDOR_BROWSER visar dem på sajten,
# https://<värd>/~<namn>/<sida>, utan något i DNS. De ligger i /data/sidor bredvid kontona, och
# bara på en monterad volym. Byggtjänsten är en egen tjänst hos Railway som heter vy-bygg; tills
# den finns bygger sajten inget, och säger det på /bygg. VY_SIDOR_ZONE (sidor.vyber.se) lägger till
# vy://-adresserna när DNS-posterna finns.
ENV VY_DIR=/srv VY_PUBLIC_KEY=/srv/dev.key.pub PORT=8080 VY_ID_DIR=/data/id VY_BREV_RELAY=1 \
    VY_SIDOR_BROWSER=1 VY_BYGG_URL=http://vy-bygg.railway.internal:8080
EXPOSE 8080
ENTRYPOINT ["/vy-serve"]
