# Deploying to a VPS

How to run the platform on a single VPS (Ubuntu/Debian, at least 2 GB RAM and 40 GB+ disk). The examples use `example.com` for the dashboard and `demo.example.com` for showcases.

Status: the production Caddy config was tested locally with Caddy's internal CA (showcase HTTPS, wildcard, main site, HTTP redirect, health-check port, visitor IPs in the access log), and the Caddy image with the Cloudflare module builds and passes `caddy validate`. **It has not been tried on a real VPS** with real DNS and Let's Encrypt certificates.

## Overview

```
Internet ─▶ :443 Caddy (container) ─┬─ example.com        ─▶ app on the host :8000
                                    └─ *.demo.example.com ─▶ "apps" server :80 inside Caddy
                                                              └─ one route per showcase (Admin API)
           :80  Caddy ─▶ 308 redirect to https
127.0.0.1:8081 ─▶ "apps" server (platform health checks)
172.31.250.2:2019 ─▶ Admin API (autodeploy-control network, host only)
```

The Rust app, queue worker, and scheduler run on the host under systemd. Caddy and the `apps-db` Postgres run in Docker. The app's own Postgres can run on the host or in another container.

## 1. DNS (Cloudflare)

- `A example.com → VPS IP`
- `A *.demo.example.com → VPS IP`
- Create an API token: *My Profile → API Tokens → Create Token → Edit zone DNS*, limited to the `example.com` zone. Caddy uses it for the DNS challenge, since Let's Encrypt only issues wildcard certificates through DNS challenges.
- With Cloudflare's proxy (orange cloud) on, the visitor IP Caddy sees is Cloudflare's. Start with **DNS only** (grey cloud).

## 2. Server packages

```bash
sudo apt install -y docker.io docker-compose-v2 git postgresql
sudo useradd -r -m -d /srv/autodeploy -s /bin/bash autodeploy
sudo usermod -aG docker autodeploy
sudo ufw allow 22,80,443/tcp && sudo ufw allow 443/udp
# Caddy (fixed address on the autodeploy-control network) reaches the app on the host; showcases don't.
sudo ufw allow from 172.31.250.2 to any port 8000 proto tcp
sudo ufw enable
```

Port 8000 (the app) is open to Caddy only. Showcases live on the `autodeploy-apps` network and must reach neither the app nor Caddy's Admin API: the Admin API listens only on `172.31.250.2` (the `autodeploy-control` network), and Docker isolates traffic between bridges. The app trusts `X-Forwarded-For` only from that address.

## 3. Build and copy

On a build machine (or on the VPS):

```bash
cargo build --release
npm ci && npm run build
```

Copy to `/srv/autodeploy`: the binary `target/release/prototype_auto_deploy`, the `public/`, `resources/views/`, `docker/templates/`, and `deploy/` folders, and create `storage/`.

## 4. Production `.env`

What differs from local:

```ini
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:...            # ./prototype_auto_deploy key:generate --show
APP_URL=https://example.com
SERVER_HOST=0.0.0.0           # so Caddy in Docker can reach the app (port 8000 is firewalled)
DATABASE_URL=postgres://autodeploy:...@127.0.0.1/autodeploy

APPS_DOMAIN=demo.example.com
APPS_SCHEME=https
APPS_PORT=443
CADDY_ADMIN_URL=http://172.31.250.2:2019   # reachable from the host only
CADDY_HTTP_URL=http://127.0.0.1:8081
WAKE_UPSTREAM=172.31.250.1:8000            # gateway of the autodeploy-control network = the host

APPS_DB_PASSWORD=...          # initial password only; the platform clears it
CLOUDFLARE_API_TOKEN=...
SCALE_TO_ZERO_MINUTES=30      # optional, saves RAM

GITHUB_CLIENT_ID=...          # a separate GitHub App for production,
GITHUB_CLIENT_SECRET=...      # callback https://example.com/auth/github/callback
GITHUB_APP_SLUG=...
GITHUB_WEBHOOK_SECRET=...     # webhook https://example.com/api/webhooks/github
ADMIN_GITHUB_USERS=...
```

## 5. Caddy and the showcase database

```bash
cd /srv/autodeploy
SITE_DOMAIN=example.com APPS_DOMAIN=demo.example.com ACME_EMAIL=you@example.com deploy/render-caddy.sh
docker compose -f deploy/docker-compose.prod.yml --env-file .env up -d --build
docker logs -f autodeploy-caddy   # wait for "certificate obtained successfully" for *.demo.example.com
```

Run `render-caddy.sh` once (or when the domains change). Caddy runs with `--resume`, so showcase routes added by the platform survive restarts, and `caddy:sync` restores any that go missing.

## 6. systemd

```bash
sudo cp deploy/systemd/autodeploy*.{service,timer} /etc/systemd/system/
sudo -u autodeploy ./prototype_auto_deploy migrate --force
sudo systemctl daemon-reload
sudo systemctl enable --now autodeploy autodeploy-worker autodeploy-schedule.timer
```

- `autodeploy`: the web server.
- `autodeploy-worker`: the queue worker that runs deploys (needs the `docker` group). On restart it finishes the running deploy first (`KillMode=mixed`, 65-minute limit).
- `autodeploy-schedule.timer`: `schedule:run` every minute (showcase visits, scale-to-zero, backups at 02:30, image and build-cache cleanup at 03:00, `caddy:sync`).

## 7. Updating

```bash
# copy the new binary and public/build, then:
sudo -u autodeploy ./prototype_auto_deploy migrate --force
sudo systemctl restart autodeploy autodeploy-worker
```

## Checks after installing

- `https://example.com/up` → 200.
- Sign in with GitHub, add a project, wait for it to go live, open `https://{slug}.demo.example.com`.
- `/admin/system` shows containers, disk, and backups.
- The next morning there is a `storage/app/backups/apps-db/*.sql.gz` file (once a project has a database).
