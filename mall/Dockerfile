# syntax=docker/dockerfile:1
# min-sida som en egen sajt. Railway, eller en annan värd som bygger en Dockerfile, behöver bara
# det här repot: https://github.com/hammandevab/vy/blob/main/docs/RAILWAY.md
#
#   docker build -t min-sida . && docker run -p 8080:8080 min-sida
#
# Sedan finns sidan på http://localhost:8080/webb/min-sida och vy://localhost:8080/min-sida.

# 1. Vy:s verktyg, vid samma commit som SDK:t i Cargo.toml. Steget är långt första gången och
#    ligger sedan kvar i värdens cache tills raden ARG VY ändras.
FROM rust:1.97-slim-bookworm AS verktyg
ENV RUSTUP_TOOLCHAIN=1.97.0 CARGO_NET_RETRY=10 CARGO_BUILD_JOBS=4
RUN apt-get update \
    && apt-get install -y --no-install-recommends git clang llvm \
    && rm -rf /var/lib/apt/lists/* \
    && rustup toolchain install 1.97.0 --profile minimal --target wasm32-unknown-unknown
ARG VY=4c425398b836aca1d6cb5573218f2bd23eaca124
WORKDIR /vy
RUN git init -q . \
    && for paus in 5 20 60 0; do \
         git fetch -q --depth 1 https://github.com/hammandevab/vy "$VY" && break; \
         [ "$paus" != 0 ] && sleep "$paus" || exit 1; \
       done \
    && git checkout -q FETCH_HEAD
RUN cargo build --release --locked -p vy-dev
# Webbvisningen, som visar sidan i en vanlig webbläsare.
RUN CC_wasm32_unknown_unknown=clang AR_wasm32_unknown_unknown=llvm-ar CARGO_TARGET_DIR=/vy/target \
      cargo build --release --locked --manifest-path tools/webb-prov/Cargo.toml --target wasm32-unknown-unknown \
    && tools/webb_site.sh target/wasm32-unknown-unknown/release/vy_webb_prov.wasm /webb

# 2. Sidan: byggd, kontrollerad mot ABI:t och manifestet, och signerad med en nyckel som ingen
#    behåller. Ett fel här stoppar bygget, och den förra versionen ligger kvar hos värden.
FROM verktyg AS sida
WORKDIR /sida
COPY . .
RUN /vy/target/release/vy-dev build . --key /tmp/bygg.key --out /sajt/min-sida.vyp \
    && cp -r /webb/webb /sajt/webb \
    && if [ -f room/Cargo.toml ]; then \
         cargo build --release --target wasm32-unknown-unknown --manifest-path room/Cargo.toml --target-dir /rum \
         && cp /rum/wasm32-unknown-unknown/release/*.wasm /sajt/min-sida.room.wasm; \
       fi

# 3. Det som körs: sajten och ett program. Sidan signeras om när det startar, med utgivarens
#    nyckel: VY_KEY, eller en som skapas på volymen, eller en tillfällig.
FROM debian:bookworm-slim
COPY --from=verktyg /vy/target/release/vy-dev /usr/local/bin/vy-dev
COPY --from=sida /sajt /sajt
ENV PORT=8080
EXPOSE 8080
CMD ["vy-dev", "host", "/sajt"]
