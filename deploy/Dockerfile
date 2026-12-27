# Image situs Kala. `dist/` dibuat dulu dengan `cargo xtask build`, jadi di sini tidak ada yang dikompilasi:
#   cargo xtask build && docker build -f deploy/Dockerfile -t kala .

# Kompresi berjalan di mesin pembuatnya, supaya image ARM tidak perlu ditiru lewat QEMU.
FROM --platform=$BUILDPLATFORM node:22-alpine AS pack
COPY deploy/compress.mjs /
COPY dist /site
RUN node /compress.mjs /site

FROM caddy:2.11-alpine
COPY deploy/Caddyfile /etc/caddy/Caddyfile
COPY --from=pack /site /srv
EXPOSE 80 443
