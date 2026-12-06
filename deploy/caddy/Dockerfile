# Caddy with the Cloudflare DNS module, which the wildcard certificate for every showcase
# subdomain needs: Let's Encrypt only issues wildcards through a DNS challenge.
FROM caddy:2-builder-alpine AS builder
RUN xcaddy build --with github.com/caddy-dns/cloudflare

FROM caddy:2-alpine
COPY --from=builder /usr/bin/caddy /usr/bin/caddy
