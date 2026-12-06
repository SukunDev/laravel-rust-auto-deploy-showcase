#!/bin/sh
# Writes deploy/caddy/caddy.prod.json from the template, for this server's domains.
#
#   SITE_DOMAIN=example.com APPS_DOMAIN=demo.example.com deploy/render-caddy.sh
#
# The wildcard certificate for *.APPS_DOMAIN comes from Let's Encrypt through a Cloudflare DNS
# challenge, so CLOUDFLARE_API_TOKEN (Zone.DNS edit) must be set in Caddy's environment.
# ISSUER=internal uses Caddy's own CA instead, for trying the config on a machine without DNS.
set -eu

: "${SITE_DOMAIN:?set SITE_DOMAIN, such as example.com}"
: "${APPS_DOMAIN:?set APPS_DOMAIN, such as demo.example.com}"
APP_UPSTREAM="${APP_UPSTREAM:-172.31.250.1:8000}"
ACME_EMAIL="${ACME_EMAIL:-}"

case "${ISSUER:-cloudflare}" in
    cloudflare)
        issuer='{ "module": "acme", "email": "'"$ACME_EMAIL"'", "challenges": { "dns": { "provider": { "name": "cloudflare", "api_token": "{env.CLOUDFLARE_API_TOKEN}" } } } }'
        ;;
    internal)
        issuer='{ "module": "internal" }'
        ;;
    *)
        echo "ISSUER must be cloudflare or internal" >&2
        exit 1
        ;;
esac

here="$(dirname "$0")"
sed -e "s|__SITE_DOMAIN__|$SITE_DOMAIN|g" \
    -e "s|__APPS_DOMAIN__|$APPS_DOMAIN|g" \
    -e "s|__APP_UPSTREAM__|$APP_UPSTREAM|g" \
    -e "s|__ISSUER__|$issuer|" \
    "$here/caddy/caddy.prod.json.template" > "$here/caddy/caddy.prod.json"

echo "Wrote $here/caddy/caddy.prod.json"
