use std::path::Path;

use laravel::prelude::*;
use laravel::process::{self, Process};

use crate::config::services::Platform;

pub const PORT_LABEL: &str = "autodeploy.port";
const PROJECT_LABEL: &str = "autodeploy.project";
const HOST_LABEL: &str = "autodeploy.host";

const COMMON_HTTP_PORTS: [u16; 4] = [80, 8080, 3000, 8000];

/// A container that belongs to a project, and the subdomain label it serves.
pub struct Container {
    pub name: String,
    pub host: String,
}

/// Builds an image. `args` are plain build arguments, while each of `secrets` is passed
/// by name only and read from the CLI's environment, so its value never appears in
/// the command line, in `ps`, or in the error message of a failed build.
pub fn build(context: &str, dockerfile: &str, tag: &str, args: &[(&str, String)], secrets: &[(&str, &str)]) -> Process {
    let mut command = vec![
        "docker".to_owned(),
        "build".to_owned(),
        "--progress=plain".to_owned(),
        "-f".to_owned(),
        dockerfile.to_owned(),
        "-t".to_owned(),
        tag.to_owned(),
    ];

    for (name, value) in args {
        command.extend(["--build-arg".to_owned(), format!("{name}={value}")]);
    }

    for (name, _) in secrets {
        command.extend(["--build-arg".to_owned(), (*name).to_owned()]);
    }

    command.push(context.to_owned());

    Process::new(command)
        .envs(secrets.iter().copied())
        .env("DOCKER_BUILDKIT", "1")
        .timeout(20.minutes())
        .idle_timeout(10.minutes())
}

pub struct Run<'a> {
    pub image: &'a str,
    pub name: &'a str,
    pub project_id: i64,
    pub host: &'a str,
    pub env: &'a [(&'a str, &'a str)],
}

pub async fn run(platform: &Platform, run: Run<'_>) -> laravel::Result<()> {
    let mut command = vec![
        "docker".to_owned(),
        "run".to_owned(),
        "--detach".to_owned(),
        "--name".to_owned(),
        run.name.to_owned(),
        "--network".to_owned(),
        platform.network.clone(),
        "--restart".to_owned(),
        "unless-stopped".to_owned(),
        "--memory".to_owned(),
        platform.memory_limit.clone(),
        "--label".to_owned(),
        format!("{PROJECT_LABEL}={}", run.project_id),
        "--label".to_owned(),
        format!("{HOST_LABEL}={}", run.host),
    ];

    // Like build secrets, values come from the CLI's environment rather than the command line...
    for (name, _) in run.env {
        command.extend(["--env".to_owned(), (*name).to_owned()]);
    }

    command.push(run.image.to_owned());

    Process::new(command)
        .envs(run.env.iter().copied())
        .run()
        .await?
        .ensure_successful()?;

    Ok(())
}

/// The port the app listens on: the `autodeploy.port` label wins, because base images
/// such as `caddy` also expose admin and TLS ports that must never be routed to.
pub async fn app_port(image: &str) -> laravel::Result<Option<u16>> {
    let result = process::run(["docker", "image", "inspect", "--format", "{{json .Config}}", image])
        .await?
        .ensure_successful()?;

    let config: serde_json::Value = serde_json::from_str(result.output().trim())?;

    if let Some(port) = config["Labels"][PORT_LABEL].as_str().and_then(|port| port.parse().ok()) {
        return Ok(Some(port));
    }

    let exposed: Vec<u16> = config["ExposedPorts"]
        .as_object()
        .into_iter()
        .flat_map(|ports| ports.keys())
        .filter_map(|port| port.strip_suffix("/tcp")?.parse().ok())
        .collect();

    Ok(COMMON_HTTP_PORTS
        .into_iter()
        .find(|port| exposed.contains(port))
        .or_else(|| exposed.into_iter().min()))
}

pub async fn is_running(name: &str) -> laravel::Result<bool> {
    let result = process::run(["docker", "inspect", "--format", "{{.State.Running}}", name]).await?;

    Ok(result.successful() && result.output().trim() == "true")
}

pub async fn logs(name: &str) -> laravel::Result<String> {
    let result = process::run(["docker", "logs", "--tail", "50", name]).await?;

    Ok(format!("{}{}", result.output(), result.error_output()))
}

/// Every container of a project, found by label rather than by name, since one
/// project's slug may prefix another's (`shop` and `shop-two`).
pub async fn containers(project_id: i64) -> laravel::Result<Vec<Container>> {
    let filter = format!("label={PROJECT_LABEL}={project_id}");
    let format = format!("{{{{.Names}}}} {{{{.Label \"{HOST_LABEL}\"}}}}");

    let result = process::run(["docker", "ps", "--all", "--filter", &filter, "--format", &format])
        .await?
        .ensure_successful()?;

    Ok(result
        .output()
        .lines()
        .filter_map(|line| {
            let (name, host) = line.trim().split_once(' ')?;

            Some(Container {
                name: name.to_owned(),
                host: host.to_owned(),
            })
        })
        .collect())
}

/// The tags of every image built for a project, which are its deployment ids.
pub async fn image_tags(slug: &str) -> laravel::Result<Vec<String>> {
    let repository = format!("autodeploy/{slug}");
    let result = process::run(["docker", "image", "ls", &repository, "--format", "{{.Tag}}"])
        .await?
        .ensure_successful()?;

    Ok(result
        .output()
        .lines()
        .map(|tag| tag.trim().to_owned())
        .filter(|tag| !tag.is_empty() && tag != "<none>")
        .collect())
}

/// Removes an image, leaving it alone if a container still uses it.
pub async fn remove_image(image: &str) -> laravel::Result<()> {
    process::run(["docker", "image", "rm", image]).await?;

    Ok(())
}

/// Removes build cache unused for `hours`. Only the `until` filter is used, since older Docker
/// releases name the size limits differently (`--keep-storage` against `--max-used-space`).
pub async fn prune_build_cache(hours: u64) -> laravel::Result<()> {
    let until = format!("until={hours}h");
    process::run(["docker", "builder", "prune", "--force", "--filter", &until])
        .await?
        .ensure_successful()?;

    Ok(())
}

pub async fn stop(name: &str) -> laravel::Result<()> {
    process::run(["docker", "stop", name]).await?.ensure_successful()?;

    Ok(())
}

pub async fn start(name: &str) -> laravel::Result<()> {
    process::run(["docker", "start", name]).await?.ensure_successful()?;

    Ok(())
}

pub async fn remove(name: &str) -> laravel::Result<()> {
    process::run(["docker", "rm", "--force", name]).await?;

    Ok(())
}

/// Saves a 1280×800 screenshot of `url` to `directory/file`, running headless Chrome
/// inside the apps network so it reaches the container directly, as Caddy does.
/// Saves a screenshot of `url`. `resolve` is a Chrome host resolver rule, such as
/// `MAP shop.demo.example.com:80 app-shop-3:3000`, that sends the address to a container.
pub async fn screenshot(
    platform: &Platform,
    url: &str,
    resolve: &str,
    directory: &Path,
    file: &str,
) -> laravel::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    let owner = tokio::fs::metadata(directory).await?;
    let volume = format!("{}:/out", directory.to_string_lossy());
    let user = format!("{}:{}", owner.uid(), owner.gid());
    let output = format!("--screenshot=/out/{file}");
    let resolve = format!("--host-resolver-rules={resolve}");

    let result = Process::new([
        "docker",
        "run",
        "--rm",
        "--network",
        &platform.network,
        "--user",
        &user,
        "--env",
        "HOME=/tmp",
        "--volume",
        &volume,
        &platform.screenshot_image,
        "--no-sandbox",
        "--hide-scrollbars",
        "--virtual-time-budget=5000",
        "--window-size=1280,800",
        &resolve,
        &output,
        url,
    ])
    .timeout(2.minutes())
    .run()
    .await?;

    Ok(result.successful())
}

/// A showcase container as the system page shows it, with its resource use while running.
#[derive(Debug, serde::Serialize)]
pub struct ContainerStatus {
    pub name: String,
    pub host: String,
    /// `running`, `exited` (stopped, also while asleep), and so on.
    pub state: String,
    /// Docker's own wording, such as "Up 3 hours".
    pub status: String,
    /// Such as "32.01MiB / 512MiB"; only while running.
    pub memory: Option<String>,
    pub cpu: Option<String>,
}

/// Every showcase container, running or not, with memory and CPU from one `docker stats` read.
pub async fn container_statuses() -> laravel::Result<Vec<ContainerStatus>> {
    #[derive(serde::Deserialize)]
    struct Listed {
        #[serde(rename = "Names")]
        name: String,
        #[serde(rename = "State")]
        state: String,
        #[serde(rename = "Status")]
        status: String,
        #[serde(rename = "Labels")]
        labels: String,
    }
    #[derive(serde::Deserialize)]
    struct Stats {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "MemUsage")]
        memory: String,
        #[serde(rename = "CPUPerc")]
        cpu: String,
    }

    let filter = format!("label={HOST_LABEL}");
    let listed = process::run(["docker", "ps", "--all", "--filter", &filter, "--format", "{{json .}}"])
        .await?
        .ensure_successful()?;
    let containers: Vec<Listed> = listed
        .output()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    if containers.is_empty() {
        return Ok(Vec::new());
    }

    let stats = process::run(["docker", "stats", "--no-stream", "--format", "{{json .}}"])
        .await?
        .ensure_successful()?;
    let stats: Vec<Stats> = stats
        .output()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();

    Ok(containers
        .into_iter()
        .map(|container| {
            let used = stats.iter().find(|stats| stats.name == container.name);
            let host = container
                .labels
                .split(',')
                .find_map(|label| label.strip_prefix(&format!("{HOST_LABEL}=")))
                .unwrap_or_default()
                .to_owned();

            ContainerStatus {
                host,
                memory: used.map(|used| used.memory.clone()),
                cpu: used.map(|used| used.cpu.clone()),
                name: container.name,
                state: container.state,
                status: container.status,
            }
        })
        .collect())
}

/// One line of `docker system df`: images, containers, volumes, or build cache.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct DiskUsage {
    #[serde(rename(deserialize = "Type"))]
    pub kind: String,
    #[serde(rename(deserialize = "TotalCount"))]
    pub count: String,
    #[serde(rename(deserialize = "Size"))]
    pub size: String,
    #[serde(rename(deserialize = "Reclaimable"))]
    pub reclaimable: String,
}

pub async fn disk_usage() -> laravel::Result<Vec<DiskUsage>> {
    let result = process::run(["docker", "system", "df", "--format", "{{json .}}"])
        .await?
        .ensure_successful()?;

    Ok(result
        .output()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect())
}
