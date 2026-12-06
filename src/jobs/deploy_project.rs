use std::path::{Path, PathBuf};
use std::time::Instant;

use base64::Engine;
use laravel::cache;
use laravel::config::Section;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::process::{self, Process};
use laravel::queue::{Attempt, Queueable, job};
use laravel::stream::StreamExt;
use laravel::task;

use crate::config::services::{GitHub, Platform};
use crate::models::{Deployment, DeploymentEnvironment, DeploymentStatus, EnvironmentVariable, Project, User};
use crate::services::frameworks::{self, Framework};
use crate::services::{caddy, docker, github, scale_to_zero};

pub const SCREENSHOTS: &str = "storage/app/public/screenshots";

#[derive(Queueable)]
pub struct DeployProject {
    pub deployment: Deployment,
}

/// Records a deployment of `branch` and queues it: the production branch deploys to
/// the project's own subdomain, and any other branch to a preview subdomain.
pub async fn queue_deployment(project: &Project, branch: &str) -> laravel::Result<Deployment> {
    let deployment = create!(Deployment {
        project,
        branch,
        environment: project.environment_for(branch),
    })
    .await?;

    DeployProject {
        deployment: deployment.clone(),
    }
    .dispatch()
    .await?;

    Ok(deployment)
}

struct Deployed {
    container: String,
    screenshot: Option<String>,
}

// Waiting for another deploy releases the job, so it may take many attempts; an error still fails it at once.
#[job(name = "deployments.deploy", timeout = 30.minutes(), retry_for = 2.hours(), max_errors = 1)]
impl DeployProject {
    async fn handle(
        self,
        attempt: &Attempt,
        platform: Section<Platform>,
        github: Section<GitHub>,
    ) -> laravel::Result<()> {
        let deployment = self.deployment;
        let project = Project::find_or_fail(deployment.project_id).await?;

        // Two builds of one subdomain would race for its route and remove each other's containers.
        let lock = cache::lock(&format!("deploy:{}", deployment.host(&project)), 35.minutes())?;
        let ran = lock
            .get(async || run(deployment.clone(), &project, &platform, &github).await)
            .await?;

        if ran.is_none() {
            attempt.release(15.seconds());
        }

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let mut deployment = self.deployment;

        update!(deployment {
            status: DeploymentStatus::Failed,
            error: error.to_string(),
            finished_at: laravel::now(),
        })
        .await
    }
}

async fn run(
    mut deployment: Deployment,
    project: &Project,
    platform: &Platform,
    github: &GitHub,
) -> laravel::Result<()> {
    // A push that landed while this one waited makes it pointless: skip straight to the newest.
    let newer = Deployment::query()
        .filter(
            Deployment::project_id.eq(project.id)
                & Deployment::id.gt(deployment.id)
                & Deployment::status.eq(DeploymentStatus::Queued)
                & same_target(&deployment),
        )
        .count()
        .await?;
    if newer > 0 {
        return update!(deployment {
            status: DeploymentStatus::Superseded,
            error: "Skipped because a newer deploy is waiting",
            finished_at: laravel::now(),
        })
        .await;
    }

    update!(deployment {
        status: DeploymentStatus::Building,
        started_at: laravel::now(),
    })
    .await?;

    let checkout = Path::new(&platform.builds_path).join(format!("{}-{}", deployment.host(project), deployment.id));
    let mut log = BuildLog::new(deployment);
    let result = deploy(platform, github, project, &checkout, &mut log).await;

    if let Err(error) = &result {
        log.line(&format!("\n✗ {error}")).await?;
    }

    let mut deployment = log.finish().await?;
    let _ = tokio::fs::remove_dir_all(&checkout).await;

    match result {
        Ok(deployed) => {
            update!(deployment {
                status: DeploymentStatus::Running,
                container_name: deployed.container,
                screenshot: deployed.screenshot,
                finished_at: laravel::now(),
            })
            .await?;

            supersede_previous(project, &deployment).await?;

            prune_images(project).await
        }
        Err(error) => {
            tracing::warn!(deployment = deployment.id, %error, "deployment failed");

            // A container that started before a later step failed would never be cleaned up...
            docker::remove(&deployment.container_name_for(project)).await?;

            update!(deployment {
                status: DeploymentStatus::Failed,
                error: error.to_string(),
                finished_at: laravel::now(),
            })
            .await?;

            prune_images(project).await
        }
    }
}

/// Keeps the images of running deployments plus the last replaced production one, for a
/// rollback; every other image only fills the disk (a Next.js image can pass 1 GB).
async fn prune_images(project: &Project) -> laravel::Result<()> {
    let active = Deployment::query()
        .filter(
            Deployment::project_id.eq(project.id)
                & Deployment::status.is_in([
                    DeploymentStatus::Running,
                    DeploymentStatus::Queued,
                    DeploymentStatus::Building,
                ]),
        )
        .get()
        .await?;
    let keep: Vec<String> = active
        .into_iter()
        .chain(project.rollback_target().await?)
        .map(|deployment| deployment.id.to_string())
        .collect();

    for tag in docker::image_tags(&project.slug).await? {
        if !keep.contains(&tag) {
            docker::remove_image(&format!("autodeploy/{}:{tag}", project.slug)).await?;
        }
    }

    Ok(())
}

async fn deploy(
    platform: &Platform,
    github: &GitHub,
    project: &Project,
    checkout: &Path,
    log: &mut BuildLog,
) -> laravel::Result<Deployed> {
    let variables = environment(project, log.deployment.environment).await?;
    let env: Vec<(&str, &str)> = variables
        .iter()
        .map(|variable| (variable.key.as_str(), variable.value.as_str()))
        .collect();
    let image = log.deployment.image_tag(project);

    match log.deployment.rollback_of {
        Some(source) => {
            // Tagging the old image under this deployment's id keeps image pruning keyed by deployment.
            let source = format!("autodeploy/{}:{source}", project.slug);
            log.line(&format!("→ Rollback: reusing image {source}")).await?;
            process::run(["docker", "tag", &source, &image])
                .await?
                .ensure_successful()
                .map_err(|_| {
                    laravel::Error::msg(format!(
                        "image {source} no longer exists, so it cannot be rolled back to"
                    ))
                })?;
        }
        None => build(github, project, checkout, &image, &env, log).await?,
    }

    let port = docker::app_port(&image).await?.ok_or_else(|| {
        laravel::Error::msg("the image has no EXPOSE or autodeploy.port label, so the app port is unknown")
    })?;

    let host = log.deployment.host(project);
    let container = log.deployment.container_name_for(project);
    docker::remove(&container).await?;

    // Laravel Rust answers only its APP_URL's host in production, so it needs its own address,
    // and a key that outlives the container, or every restart signs everyone out and leaves
    // encrypted data unreadable.
    let laravel_rust = log.deployment.framework.as_deref() == Some(Framework::LaravelRust.name());
    let url = platform.url_for(&host);
    let key = match laravel_rust {
        true => app_key(project, log).await?,
        false => None,
    };
    let mut env = env;
    if let Some(key) = &key {
        env.push(("APP_KEY", key));
    }
    if laravel_rust {
        if !env.iter().any(|(key, _)| *key == "APP_URL") {
            env.push(("APP_URL", &url));
        }
        if !env.iter().any(|(key, _)| *key == "DATABASE_URL") {
            log.line("! Laravel Rust without DATABASE_URL: create a database in Settings if the app uses database sessions, cache, or queues")
                .await?;
        }
    }

    log.line(&format!("→ Run container {container} (port {port})")).await?;
    docker::run(
        platform,
        docker::Run {
            image: &image,
            name: &container,
            project_id: project.id,
            host: &host,
            env: &env,
        },
    )
    .await?;

    let upstream = format!("{container}:{port}");
    wait_until_healthy(platform, &container, &upstream, &host, log).await?;

    log.line(&format!("→ Route subdomain {}", log.deployment.url(project)))
        .await?;
    // A visitor may be waking the sleeping version right now; switch only between wakes.
    cache::lock(&scale_to_zero::wake_lock(&host), 1.minutes())?
        .block(3.minutes())
        .get(async || caddy::route(platform, &host, &upstream).await)
        .await?;

    let screenshot = screenshot(platform, &host, &upstream, log.deployment.id).await;
    if screenshot.is_none() {
        log.line("! Screenshot failed, the deploy carries on").await?;
    }

    log.line(&format!("✓ Live at {}", log.deployment.url(project))).await?;

    Ok(Deployed { container, screenshot })
}

/// Clones the branch and builds it into `image`, with a generated Dockerfile when the repo has none.
async fn build(
    github: &GitHub,
    project: &Project,
    checkout: &Path,
    image: &str,
    env: &[(&str, &str)],
    log: &mut BuildLog,
) -> laravel::Result<()> {
    let checkout_path = checkout.to_string_lossy().into_owned();
    let _ = tokio::fs::remove_dir_all(checkout).await;
    let branch = log.deployment.branch.clone();

    log.line(&format!("→ Clone {} ({branch})", project.repo_url)).await?;
    log.stream(clone(github, project, &branch, &checkout_path).await?)
        .await?;

    let head = process::run(["git", "-C", &checkout_path, "log", "-1", "--format=%h%n%s"])
        .await?
        .ensure_successful()?
        .output()
        .trim()
        .to_owned();
    let mut head = head.lines();
    let commit = head.next().unwrap_or_default().trim().to_owned();
    let message = head.next().map(str::to_owned);

    let context = match &project.root_directory {
        Some(root) => checkout.join(root),
        None => checkout.to_path_buf(),
    };

    if !tokio::fs::try_exists(&context).await.unwrap_or(false) {
        return Err(laravel::Error::msg("root directory not found in the repository"));
    }

    let framework = match project.framework.as_deref().and_then(Framework::from_name) {
        Some(framework) => framework,
        None => frameworks::detect_checkout(&context).await?,
    };
    let manager = frameworks::prepare(&context, framework, &build_cache_key(project)).await?;

    update!(log.deployment {
        commit_sha: commit.clone(),
        commit_message: message,
        framework: framework.name(),
    })
    .await?;
    let installer = manager.map_or_else(String::new, |manager| format!(", package manager: {}", manager.name()));
    log.line(&format!(
        "→ Commit {commit}, framework: {}{installer}",
        framework.name()
    ))
    .await?;

    if framework.reads_dotenv() && !env.is_empty() {
        write_dotenv(&context, framework, env).await?;
    }

    if !env.is_empty() {
        log.line(&format!("→ {} environment variable(s) injected", env.len()))
            .await?;
    }

    let mut args = Vec::new();
    if let Some(command) = &project.build_command {
        args.push(("BUILD_COMMAND", command.clone()));
    }
    if let Some(directory) = &project.output_directory {
        args.push(("OUTPUT_DIR", directory.clone()));
    }

    // A repository's own Dockerfile reads variables only through the build args it declares...
    let secrets: &[(&str, &str)] = if framework == Framework::Dockerfile { env } else { &[] };

    let context_path = context.to_string_lossy().into_owned();
    let dockerfile = PathBuf::from(&context_path).join(framework.dockerfile());

    log.line(&format!("→ Build image {image}")).await?;
    log.stream(docker::build(
        &context_path,
        &dockerfile.to_string_lossy(),
        image,
        &args,
        secrets,
    ))
    .await
}

/// Waits until the new container answers HTTP through Caddy on a throwaway host, so a wrong
/// port or a crashing app fails the deploy instead of replacing a working site with a 502.
async fn wait_until_healthy(
    platform: &Platform,
    container: &str,
    upstream: &str,
    host: &str,
    log: &mut BuildLog,
) -> laravel::Result<()> {
    let probe = format!("hc-{}", log.deployment.id);
    let checking = !platform.caddy_http_url.is_empty();

    if checking {
        log.line("→ Check the app answers HTTP").await?;
        caddy::probe(platform, &probe, upstream, host).await?;
    }

    let result = probe_until_healthy(platform, container, &probe, checking, log).await;

    if checking {
        caddy::unroute(platform, &probe).await?;
    }

    result
}

async fn probe_until_healthy(
    platform: &Platform,
    container: &str,
    probe: &str,
    checking: bool,
    log: &mut BuildLog,
) -> laravel::Result<()> {
    let started = Instant::now();
    loop {
        task::sleep(1.seconds()).await;

        if !docker::is_running(container).await? {
            let output = docker::logs(container).await?;
            log.line(&output).await?;

            return Err(laravel::Error::msg("the container stopped right after starting"));
        }

        if !checking {
            return Ok(());
        }

        let response = client::get(&platform.caddy_http_url)
            .header("host", format!("{probe}.{}", platform.domain))
            .timeout(10.seconds())
            .await;

        let last = match response {
            Ok(response) if response.status().as_u16() < 500 => {
                log.line(&format!("✓ App answers HTTP {}", response.status().as_u16()))
                    .await?;
                return Ok(());
            }
            Ok(response) => format!("HTTP {}", response.status().as_u16()),
            Err(error) => error.to_string(),
        };

        if started.elapsed().as_secs() >= platform.health_check_seconds {
            let output = docker::logs(container).await?;
            log.line(&output).await?;

            return Err(laravel::Error::msg(format!(
                "the app did not answer within {} seconds ({last}). Check the app port or the autodeploy.port label",
                platform.health_check_seconds
            )));
        }
    }
}

async fn clone(github: &GitHub, project: &Project, branch: &str, path: &str) -> laravel::Result<Process> {
    let mut process = Process::new([
        "git",
        "clone",
        "--depth",
        "1",
        "--branch",
        branch,
        "--",
        &project.repo_url,
        path,
    ])
    .env("GIT_TERMINAL_PROMPT", "0")
    .timeout(5.minutes());

    if let (Some(_), Some(user_id)) = (&project.github_repo, project.user_id)
        && let Some(mut user) = User::find(user_id).await?
    {
        let token = github::token(&mut user, github).await?;
        process = process.envs(github::clone_env(&token));
    }

    Ok(process)
}

/// Names a project's build caches from the app key and the project id, so no repository can
/// pick another project's cache, even with a Dockerfile of its own.
fn build_cache_key(project: &Project) -> String {
    use sha2::{Digest, Sha256};

    let key = laravel::config().app.key.clone().unwrap_or_default();
    hex::encode(&Sha256::digest(format!("autodeploy-build-cache|{key}|{}", project.id))[..12])
}

/// Gives a Laravel Rust project an `APP_KEY` variable the first time it deploys, unless it has
/// one, and returns the new key.
async fn app_key(project: &Project, log: &mut BuildLog) -> laravel::Result<Option<String>> {
    let existing = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id) & EnvironmentVariable::key.eq("APP_KEY"))
        .count()
        .await?;
    if existing > 0 {
        return Ok(None);
    }

    let key = format!(
        "base64:{}",
        base64::engine::general_purpose::STANDARD.encode(laravel::str::random(32))
    );
    create!(EnvironmentVariable {
        project,
        key: "APP_KEY",
        value: key.as_str(),
        production: true,
        preview: true,
    })
    .await?;
    log.line("→ APP_KEY generated and saved as a project environment variable")
        .await?;

    Ok(Some(key))
}

async fn environment(
    project: &Project,
    environment: DeploymentEnvironment,
) -> laravel::Result<Vec<EnvironmentVariable>> {
    let variables = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .order_by(EnvironmentVariable::key)
        .get()
        .await?;

    Ok(variables
        .into_iter()
        .filter(|variable| variable.applies_to(environment))
        .collect())
}

/// Merges the project's variables into the checkout's `.env`, so frameworks that inline
/// them at build time (Vite, Next.js) or read them from the file (Laravel) find them.
async fn write_dotenv(context: &Path, framework: Framework, env: &[(&str, &str)]) -> laravel::Result<()> {
    let mut base = tokio::fs::read_to_string(context.join(".env")).await.ok();

    if base.is_none() && framework == Framework::Laravel {
        base = tokio::fs::read_to_string(context.join(".env.example")).await.ok();
    }

    let mut lines: Vec<String> = base
        .unwrap_or_default()
        .lines()
        .filter(|line| {
            let key = line
                .trim_start()
                .trim_start_matches("export ")
                .split('=')
                .next()
                .unwrap_or_default();

            !env.iter().any(|(name, _)| *name == key.trim())
        })
        .map(str::to_owned)
        .collect();

    for (name, value) in env {
        let value = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('\n', "\\n");

        lines.push(format!("{name}=\"{value}\""));
    }

    tokio::fs::write(context.join(".env"), lines.join("\n") + "\n").await?;

    Ok(())
}

/// Shoots the showcase at its real address, resolved straight to the new container, so the app
/// sees the host visitors use without waiting on DNS or Caddy.
async fn screenshot(platform: &Platform, host: &str, upstream: &str, deployment_id: i64) -> Option<String> {
    let directory = Path::new(SCREENSHOTS);
    tokio::fs::create_dir_all(directory).await.ok()?;
    let directory = tokio::fs::canonicalize(directory).await.ok()?;
    let file = format!("{deployment_id}.png");

    let address = format!("{host}.{}", platform.domain);
    let rule = format!("MAP {address}:80 {upstream}");
    let url = format!("http://{address}/");

    match docker::screenshot(platform, &url, &rule, &directory, &file).await {
        Ok(true) => Some(format!("screenshots/{file}")),
        Ok(false) => None,
        Err(error) => {
            tracing::warn!(deployment = deployment_id, %error, "screenshot failed");
            None
        }
    }
}

async fn supersede_previous(project: &Project, current: &Deployment) -> laravel::Result<()> {
    let host = current.host(project);
    let current_container = current.container_name.clone().unwrap_or_default();

    for container in docker::containers(project.id).await? {
        if container.host == host && container.name != current_container {
            docker::remove(&container.name).await?;
        }
    }

    update!(Deployment::query().filter(
        Deployment::project_id.eq(project.id)
            & Deployment::status.eq(DeploymentStatus::Running)
            & Deployment::id.ne(current.id)
            & same_target(current)
    ) {
        status: DeploymentStatus::Superseded,
    })
    .await?;

    Ok(())
}

/// Deployments that land on the same subdomain: every production one, or previews of one branch.
fn same_target(deployment: &Deployment) -> laravel::db::Condition {
    match deployment.environment {
        DeploymentEnvironment::Production => Deployment::environment.eq(DeploymentEnvironment::Production),
        DeploymentEnvironment::Preview => {
            Deployment::environment.eq(DeploymentEnvironment::Preview) & Deployment::branch.eq(&deployment.branch)
        }
    }
}

/// Routes every running deployment that Caddy lost, as after its config volume was wiped.
/// Existing routes are left alone, so visitors never see a gap. Returns the restored hosts.
pub async fn restore_routes(platform: &Platform) -> laravel::Result<Vec<String>> {
    let running = Deployment::query()
        .filter(Deployment::status.eq(DeploymentStatus::Running) & Deployment::container_name.is_not_null())
        .get()
        .await?;
    let mut restored = Vec::new();

    for deployment in running {
        let project = Project::find_or_fail(deployment.project_id).await?;
        let host = deployment.host(&project);

        if caddy::has_route(platform, &host).await? {
            continue;
        }

        if deployment.asleep_at.is_some() {
            caddy::route_to_wake(platform, &host, deployment.id).await?;
            restored.push(host);
            continue;
        }

        let Some(port) = docker::app_port(&deployment.image_tag(&project)).await? else {
            tracing::warn!(deployment = deployment.id, "image is gone, cannot restore its route");
            continue;
        };
        let container = deployment.container_name.clone().unwrap_or_default();
        caddy::route(platform, &host, &format!("{container}:{port}")).await?;
        restored.push(host);
    }

    Ok(restored)
}

/// Removes a project's containers and Caddy routes. With `host`, only that subdomain
/// comes down, as when the branch behind a preview is deleted.
pub async fn take_down(platform: &Platform, project: &Project, host: Option<&str>) -> laravel::Result<()> {
    let mut hosts = vec![host.unwrap_or(&project.slug).to_owned()];

    for container in docker::containers(project.id).await? {
        if host.is_none_or(|host| host == container.host) {
            docker::remove(&container.name).await?;

            if !hosts.contains(&container.host) {
                hosts.push(container.host);
            }
        }
    }

    for host in hosts {
        caddy::unroute(platform, &host).await?;
    }

    if host.is_none() {
        for tag in docker::image_tags(&project.slug).await? {
            docker::remove_image(&format!("autodeploy/{}:{tag}", project.slug)).await?;
        }
    }

    Ok(())
}

/// Collects build output and writes it to the deployment at most once per second...
struct BuildLog {
    deployment: Deployment,
    pending: String,
    flushed_at: Instant,
}

impl BuildLog {
    fn new(deployment: Deployment) -> Self {
        Self {
            deployment,
            pending: String::new(),
            flushed_at: Instant::now(),
        }
    }

    async fn line(&mut self, text: &str) -> laravel::Result<()> {
        self.pending.push_str(text);
        self.pending.push('\n');

        self.flush().await
    }

    async fn stream(&mut self, process: Process) -> laravel::Result<()> {
        let mut running = process.quietly().start()?;
        let mut chunks = running.chunks();

        while let Some(output) = chunks.next().await {
            self.pending.push_str(&output.text());

            if self.flushed_at.elapsed().as_secs() >= 1 {
                self.flush().await?;
            }
        }

        running.wait().await?.ensure_successful()?;

        self.flush().await
    }

    async fn flush(&mut self) -> laravel::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }

        let log = format!("{}{}", self.deployment.log, std::mem::take(&mut self.pending));
        update!(self.deployment { log }).await?;
        self.flushed_at = Instant::now();

        Ok(())
    }

    async fn finish(mut self) -> laravel::Result<Deployment> {
        self.flush().await?;

        Ok(self.deployment)
    }
}
