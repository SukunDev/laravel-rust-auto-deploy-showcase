# Autodeploy

A small, self-hosted "Vercel" built from scratch to learn how auto-deploy platforms work: connect a Git repository, and the platform builds it with Docker, runs it as a container, and gives it its own subdomain behind Caddy. A public page shows every live site.

It is a research prototype, not a product. It runs on one machine (your laptop or a single VPS) and trusts its admins completely.

Built with [Laravel for Rust](https://laravel.com/rust) (0.2), Inertia + React + TypeScript, Tailwind, shadcn/ui, Docker, Caddy, and Postgres.

## What it does

- **Import** a repository from a GitHub App installation (private repos included) or any public Git URL.
- **Detect the framework** and write a Dockerfile when the repo has none: Dockerfile, Laravel for Rust, Laravel (FrankenPHP), Next.js (server, standalone, or static export), Vite, or plain HTML. Node templates follow the repo's package manager (npm, pnpm, yarn, bun).
- **Build and run** each deployment as its own container, with live build logs in the dashboard.
- **Health-check** the new container through Caddy before switching traffic, then route `{slug}.{APPS_DOMAIN}` to it (zero-downtime switch).
- **Auto-deploy on push** through the GitHub webhook: the production branch redeploys production, other branches get preview URLs (`{branch}--{slug}`), deleted branches are taken down.
- **Environment variables** per project (encrypted), separately for production and previews.
- **Rollback** to the previous production image without rebuilding.
- **Screenshots** of every live deployment with headless Chrome, shown on the public page.
- **Per-project Postgres databases** created from the dashboard, with nightly backups.
- **Deploy hooks**: a secret URL that triggers a production deploy.
- **Scale to zero** (off by default): idle showcases are stopped and woken up on the next visit.
- **Housekeeping**: old images and unused build cache are pruned, Caddy routes are restored if Caddy loses its state.

How a deploy works step by step is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Requirements

- Rust (see `rust-version` in `Cargo.toml`), Node 22+, and the `laravel` CLI (optional; `cargo run --` works too)
- Postgres for the app itself
- Docker with Compose

## Running locally

```bash
cp .env.example .env
# set DATABASE_URL, APPS_DB_PASSWORD, and the GitHub App values (below), then:
cargo run -- key:generate
docker compose up -d          # Caddy (:8080 for showcases, 127.0.0.1:2019 Admin API) + the apps Postgres
cargo run -- migrate
npm install
npm run dev                   # web server :8000 + queue worker + Vite
```

- Showcase page: http://localhost:8000
- Dashboard: http://localhost:8000/admin/projects
- Deployed sites: `http://{slug}.localhost:8080` (browsers resolve `*.localhost` to 127.0.0.1)

Scheduled tasks (cleanup, scale-to-zero, `caddy:sync`, backups) need `cargo run -- schedule:run` every minute, or `cargo run -- schedule:work` in a terminal.

## GitHub App

Sign-in, repository imports, and push webhooks all go through one GitHub App.

1. Open https://github.com/settings/apps/new.
2. **Homepage URL**: `http://localhost:8000`. **Callback URL**: `http://localhost:8000/auth/github/callback`. Keep **Expire user authorization tokens** checked. Leave *Request user authorization (OAuth) during installation* unchecked.
3. **Webhook**: for local work without a public URL, uncheck **Active**. To try auto-deploy, use a tunnel (e.g. `cloudflared tunnel --url http://localhost:8000`), set **Webhook URL** to `https://<tunnel>/api/webhooks/github` and **Webhook secret** to `GITHUB_WEBHOOK_SECRET`.
4. **Permissions**: Repository → *Contents: Read-only* (Metadata is read-only automatically). Account → *Email addresses: Read-only*.
5. **Subscribe to events**: *Push* (only shown while the webhook is active).
6. **Where can this GitHub App be installed?** *Only on this account*. Create it.
7. Copy the **Client ID**, generate a **client secret**, and fill `.env`:

   ```ini
   GITHUB_CLIENT_ID=Iv23...
   GITHUB_CLIENT_SECRET=...
   GITHUB_APP_SLUG=your-app-slug     # from https://github.com/apps/{slug}
   ADMIN_GITHUB_USERS=your-github-username
   ```

8. **Install** the app on the repositories you want to deploy. You can change the selection later from the Import page.

Only usernames in `ADMIN_GITHUB_USERS` (comma-separated) can sign in. With an empty list, nobody can.

## Development

```bash
cargo test                     # feature tests; git, docker, and Caddy are faked
cargo clippy --all-targets
cargo fmt
npm run types:check
npm run check
```

Tests need Postgres (`DATABASE_URL`); each test runs in its own database.

## Deploying to a VPS

See [deploy/README.md](deploy/README.md): wildcard DNS and TLS through Cloudflare, Caddy and the apps database in Docker, the app, worker, and scheduler under systemd. It has been tested locally but not yet on a real VPS.

## Known limitations

- One machine only; builds run one at a time per subdomain, and there is no build isolation beyond Docker.
- Admins are fully trusted: they can run any Dockerfile on the host's Docker daemon.
- Health checks treat any status below 500 as healthy (404 included).
- Rollback goes back one production deployment (only one spare image is kept).
- If a deploy fails after `docker run` (for example Caddy rejects the route), the new container keeps running until the next successful deploy cleans it up.
- Yarn Berry with `yarnPath` (`.yarn/releases`) isn't supported by the Node templates.
- A repo `.dockerignore` that ignores `.env` hides build-time variables from the build.
- For local testing without GitHub, repositories must be served over Git *smart HTTP* (`git http-backend`); `git clone --depth 1` doesn't work over dumb HTTP.

## License

MIT, see [LICENSE.md](LICENSE.md).
