# Architecture

How the pieces fit together and what happens during a deploy. Code references point at the files that implement each step.

## Overview

```
GitHub ──(push webhook)──▶ Laravel Rust app
                              │  dashboard /admin (Inertia + React)
                              │  public showcase page /
                              ├─▶ Postgres: users, projects, deployments, env vars, jobs, cache
                              └─▶ queue worker: DeployProject job
                                     │ git clone → detect framework
                                     │ docker build → docker run
                                     ▼
                              Docker network "autodeploy-apps"
                                     ▲
Visitor ──▶ Caddy (:8080 locally) ───┘  route: {host}.{APPS_DOMAIN} → app-{host}-{id}:{port}
            Admin API 127.0.0.1:2019 ◀── called by the job
```

| Choice | Why |
| --- | --- |
| Shell out to `git` and `docker` with `laravel::process` instead of a Docker SDK | Easy to read, and `process::fake()` makes every step testable without Docker |
| Caddy routes through its JSON Admin API | Routes change without reloads; Caddy runs with `--resume` so they survive restarts |
| One container per deployment on a shared network | Caddy reaches containers by name; no host ports to manage |
| One DNS label per host (`branch--slug`, not `slug.branch`) | A single wildcard certificate `*.demo.example.com` covers every preview |
| Database queue driver | No Redis needed |

## The deploy job

`src/jobs/deploy_project.rs`, one `DeployProject` per deployment.

1. The deployment becomes `building`.
2. `git clone --depth 1 --branch {branch} -- {repo_url} storage/builds/{host}-{id}`. For GitHub App repos the project owner's token is passed through `GIT_CONFIG_*` environment variables (an `Authorization` header), so it never appears in arguments or error messages. The token is refreshed first if it is about to expire. `GIT_TERMINAL_PROMPT=0` keeps a private repo without access from hanging.
3. The short commit and its message are read (`git log -1 --format=%h%n%s`).
4. The job moves into the project's root directory (if set). The framework comes from the project's preset, or is detected (`src/services/frameworks.rs`) in this order: `Dockerfile` → Laravel for Rust (`laravel-rust` in `Cargo.toml`) → Laravel (`artisan` + `composer.json`) → Next.js (`next` in `package.json`) → Vite → `index.html`. The import screen runs the same rules through the GitHub Contents API, without cloning.
5. Without a Dockerfile, `Dockerfile.autodeploy` is written from a template in `docker/templates/`, plus a `.dockerignore` if the repo has none. Node templates (Vite, Next, Laravel) follow the repo's package manager: from the lockfile (`pnpm-lock.yaml`, `yarn.lock`, `bun.lock`/`bun.lockb`, otherwise npm), then from `packageManager` in `package.json`. pnpm and yarn run through corepack; bun is installed with npm. The default build command follows (`pnpm run build`, …). Only manifests and lockfiles are copied before installing, so the `node_modules` layer is cached, except in workspaces (`pnpm-workspace.yaml` or `workspaces`), where the whole checkout is copied because the lockfile lists member packages.
6. Environment variables for the target (production or preview) are injected. For Vite, Next, and Laravel they are merged into `.env` in the build context (Laravel starts from `.env.example`). The static template gets no `.env`, because the whole checkout is copied to the web root. A repo's own Dockerfile receives them as `--build-arg NAME` (values come from the docker process environment, never from arguments).
7. `docker build -t autodeploy/{slug}:{deployment_id}`, with `BUILD_COMMAND` and `OUTPUT_DIR` build args when the project sets them. The log streams into `deployments.log`, written at most once a second.
8. The app port is read from the image's `autodeploy.port` label, or else picked from `EXPOSE` in the order 80, 8080, 3000, 8000, then the lowest. The label exists because base images such as `caddy` also expose their admin (2019) and TLS (443) ports. Every template sets it, and a repo's own Dockerfile can too.
9. `docker run` as `app-{host}-{id}`, with labels `autodeploy.project={id}` and `autodeploy.host={host}`, on the `autodeploy-apps` network, `--memory 512m`, `--restart unless-stopped`, and `--env NAME` per variable (values again through the process environment).
10. Health check: the container is routed temporarily at `hc-{id}.{APPS_DOMAIN}`, and the platform requests `CADDY_HTTP_URL` with that Host header every second until it answers below 500 (at most `HEALTH_CHECK_SECONDS`, default 60). The probe sends the showcase's real Host upstream, since some frameworks reject unknown hosts. If the container dies or time runs out, `docker logs` is saved and the deploy fails. The temporary route is always removed.
11. The route for `{host}.{APPS_DOMAIN}` is registered: the old `@id` is deleted, then `PUT .../routes/0`. Inserting at the front keeps the 404 fallback route last. `X-Frame-Options` is stripped from responses so previews can be framed by the dashboard and the showcase page.
12. A 1280×800 screenshot is taken by headless Chrome (`SCREENSHOT_IMAGE`, default `zenika/alpine-chrome`) on the same network and saved to `storage/app/public/screenshots/{id}.png` (served from `/storage/...`). A failed screenshot doesn't fail the deploy.
13. The deployment becomes `running`. Other containers for the same host are removed (found by label, not name prefix, so project `shop` never removes `shop-two`), and older deployments for the same target are marked `superseded`: every earlier production one, or earlier previews of the same branch.
14. On failure at any step the status becomes `failed`, the error is saved, and the new container (if it started) is removed. Jobs are not retried.
15. Project images are pruned: only images of running or queued deployments and one previous production image (for rollback) are kept.

Only one deploy builds a given subdomain at a time (cache lock `deploy:{host}`). Waiting deploys are released back to the queue every 15 seconds, and if a newer push for the same target arrived meanwhile, the older one is marked `superseded` without building.

**Rollback** (`src/http/handlers/deployment_rollbacks.rs`) creates a new deployment with `rollback_of`, tags the old image for it, and skips steps 2–8.

**Hosts**: `{host}` is the project slug for production and `{branch}--{slug}` for previews (branch lowercased, non-alphanumerics turned into `-`, cut so one DNS label stays ≤ 63 characters).

**Zero downtime**, simply: the new container is running and routed before the old one is removed.

## Other moving parts

| Part | Where | Notes |
| --- | --- | --- |
| Push webhook | `src/http/handlers/webhooks.rs` | `X-Hub-Signature-256` is verified. Production branch → production deploy, other branches → previews, deleted branch → preview taken down |
| Deploy hooks | `src/http/handlers/deploy_hooks.rs`, `project_deploy_hooks.rs` | Only the SHA-256 of the secret is stored; the URL is shown once |
| Per-project databases | `src/services/app_database.rs`, `project_databases.rs` | Database and user created in the shared `apps-db` container; `DATABASE_URL` and `DB_*` injected; nightly `pg_dumpall` backups |
| Scale to zero | `src/services/scale_to_zero.rs`, `access_log.rs`, `wakes.rs` | Caddy's access log marks visits; idle containers are stopped and their route points at `/wake/{id}` on this app, which starts the container and routes it back once it answers. Requests to `/wake` must carry a secret header that only Caddy sends (derived from `APP_KEY`) |
| Caddy recovery | `src/console/caddy_sync.rs` | Every 5 minutes, routes for running deployments that Caddy no longer knows are restored |
| System page | `src/http/handlers/system.rs` | Container status, Docker and host disk usage, latest backup |
| Public showcase page | `src/http/handlers/home.rs`, `resources/js/pages/Home.tsx` | Projects that are listed and have a running production deployment |

## Security notes

- `/admin` requires a GitHub sign-in whose username is in `ADMIN_GITHUB_USERS`.
- Project slugs match `[a-z0-9]+(-[a-z0-9]+)*` (max 40), repository URLs must be http(s), and `--` comes before the URL in `git clone`. Every command is run as an argument array, never through a shell.
- GitHub tokens are stored encrypted (`users.github_token`), as are environment variable values.
- Environment variable values are sent to the browser on the project settings page (hidden until revealed). Only admins can open it.
- In production, Caddy's Admin API listens only on a Docker network that showcases can't reach, and the app trusts `X-Forwarded-For` only from Caddy's fixed address (see `deploy/README.md`).
