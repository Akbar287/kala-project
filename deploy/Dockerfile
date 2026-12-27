# Image Kala: halamannya lewat Caddy, dan server bermain bersama. Keduanya di satu image supaya versinya selalu
# cocok. Tidak ada yang dikompilasi di sini:
#   cargo xtask build && cargo xtask build --server && docker build -f deploy/Dockerfile -t kala .

# Kompresi berjalan di mesin pembuatnya, supaya image ARM tidak perlu ditiru lewat QEMU.
FROM --platform=$BUILDPLATFORM node:22-alpine AS pack
COPY deploy/compress.mjs /
COPY dist /site
RUN node /compress.mjs /site

FROM caddy:2.11-alpine
ARG TARGETARCH
COPY deploy/Caddyfile /etc/caddy/Caddyfile
COPY target/image/core.bin /usr/local/share/kala/core.bin
COPY target/image/$TARGETARCH/kala_server /usr/local/bin/kala_server
COPY --from=pack /site /srv
ENV KALA_CORE=/usr/local/share/kala/core.bin
# 80 untuk halaman. Server bermain bersama di 8080, dijalankan `compose.yml` dengan perintah `kala_server`.
EXPOSE 80 8080
