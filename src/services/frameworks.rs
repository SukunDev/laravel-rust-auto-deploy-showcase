use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;
use tokio::fs;

pub const GENERATED_DOCKERFILE: &str = "Dockerfile.autodeploy";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Framework {
    Dockerfile,
    LaravelRust,
    Laravel,
    Next,
    Vite,
    Static,
}

/// A framework as the Configure step offers it, with the defaults its template builds with.
#[derive(Serialize)]
pub struct Preset {
    pub framework: Framework,
    pub label: &'static str,
    pub build_command: Option<&'static str>,
    pub output_directory: Option<&'static str>,
}

impl Framework {
    pub const ALL: [Framework; 6] = [
        Self::Next,
        Self::Vite,
        Self::Laravel,
        Self::LaravelRust,
        Self::Static,
        Self::Dockerfile,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dockerfile => "dockerfile",
            Self::LaravelRust => "laravel_rust",
            Self::Laravel => "laravel",
            Self::Next => "next",
            Self::Vite => "vite",
            Self::Static => "static",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|framework| framework.name() == name)
    }

    pub fn preset(self) -> Preset {
        // Only shown as a hint: the build runs the package manager the lockfile names.
        const NODE_BUILD: &str = "npm run build (or pnpm/yarn/bun, from the lockfile)";

        let (label, build_command, output_directory) = match self {
            Self::Dockerfile => ("Dockerfile", None, None),
            Self::Laravel => ("Laravel", Some(NODE_BUILD), None),
            Self::LaravelRust => ("Laravel Rust", Some(NODE_BUILD), None),
            Self::Next => ("Next.js", Some(NODE_BUILD), None),
            Self::Vite => ("Vite", Some(NODE_BUILD), Some("dist")),
            Self::Static => ("HTML statis", None, Some(".")),
        };

        Preset {
            framework: self,
            label,
            build_command,
            output_directory,
        }
    }

    pub fn dockerfile(self) -> &'static str {
        match self {
            Self::Dockerfile => "Dockerfile",
            _ => GENERATED_DOCKERFILE,
        }
    }

    /// Whether build-time environment variables reach the build through a `.env` file.
    /// Static sites copy the whole checkout into the web root, which would publish it.
    pub fn reads_dotenv(self) -> bool {
        matches!(self, Self::Laravel | Self::LaravelRust | Self::Next | Self::Vite)
    }

    fn template(self) -> Option<&'static str> {
        match self {
            Self::Dockerfile => None,
            Self::Laravel => Some(include_str!("../../docker/templates/laravel.Dockerfile")),
            Self::LaravelRust => Some(include_str!("../../docker/templates/laravel-rust.Dockerfile")),
            Self::Next => Some(include_str!("../../docker/templates/next.Dockerfile")),
            Self::Vite => Some(include_str!("../../docker/templates/vite.Dockerfile")),
            Self::Static => Some(include_str!("../../docker/templates/static.Dockerfile")),
        }
    }
}

/// Detects the framework from the names of a project's top-level files, its `package.json`, and
/// its `Cargo.toml`, so the same rules serve a local checkout and a repository read through the
/// GitHub API.
pub fn detect(files: &HashSet<String>, package: Option<&serde_json::Value>, cargo: Option<&str>) -> Option<Framework> {
    if files.contains("Dockerfile") {
        return Some(Framework::Dockerfile);
    }

    // Before Vite: a Laravel Rust app builds its frontend with Vite too.
    if cargo.is_some_and(uses_laravel_rust) {
        return Some(Framework::LaravelRust);
    }

    if files.contains("artisan") && files.contains("composer.json") {
        return Some(Framework::Laravel);
    }

    if let Some(package) = package {
        if has_dependency(package, "next") {
            return Some(Framework::Next);
        }

        if has_dependency(package, "vite") {
            return Some(Framework::Vite);
        }
    }

    files.contains("index.html").then_some(Framework::Static)
}

/// The JavaScript package manager a project installs with, chosen by its lockfile, then by the
/// `packageManager` field of its `package.json`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PackageManager {
    Npm,
    Pnpm,
    Yarn,
    Bun,
}

impl PackageManager {
    pub fn detect(files: &HashSet<String>, package: Option<&serde_json::Value>) -> Self {
        let locked = [
            ("pnpm-lock.yaml", Self::Pnpm),
            ("yarn.lock", Self::Yarn),
            ("bun.lock", Self::Bun),
            ("bun.lockb", Self::Bun),
        ]
        .into_iter()
        .find_map(|(lockfile, manager)| files.contains(lockfile).then_some(manager));

        let declared = || {
            let declared = package?["packageManager"].as_str()?;
            [Self::Pnpm, Self::Yarn, Self::Bun]
                .into_iter()
                .find(|manager| declared.starts_with(&format!("{}@", manager.name())))
        };

        locked.or_else(declared).unwrap_or(Self::Npm)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
        }
    }

    fn install(self) -> &'static str {
        match self {
            Self::Npm => "if [ -f package-lock.json ]; then npm ci; else npm install; fi",
            Self::Pnpm => "corepack enable pnpm && pnpm install --frozen-lockfile",
            Self::Yarn => "corepack enable yarn && yarn install --frozen-lockfile",
            Self::Bun => "npm install -g bun && bun install --frozen-lockfile",
        }
    }
}

/// Files that decide what `install` puts in `node_modules`, copied before the rest of the
/// checkout so an unchanged install comes from Docker's layer cache.
const MANIFESTS: [&str; 10] = [
    "package.json",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
    ".npmrc",
    ".yarnrc",
    ".yarnrc.yml",
];

/// Renders a framework's Dockerfile template for the package manager the project uses.
pub fn dockerfile(
    framework: Framework,
    files: &HashSet<String>,
    package: Option<&serde_json::Value>,
) -> Option<String> {
    framework.template().map(|template| render(template, files, package))
}

/// The Next.js Dockerfile for an app's `output`: the regular template runs `next start`.
pub fn next_dockerfile(output: NextOutput, files: &HashSet<String>, package: Option<&serde_json::Value>) -> String {
    let template = match output {
        NextOutput::Server => include_str!("../../docker/templates/next.Dockerfile"),
        NextOutput::Standalone => include_str!("../../docker/templates/next-standalone.Dockerfile"),
        NextOutput::Export => include_str!("../../docker/templates/next-export.Dockerfile"),
    };

    render(template, files, package)
}

/// Whether a `Cargo.toml` depends on the `laravel-rust` crate.
pub fn uses_laravel_rust(cargo: &str) -> bool {
    cargo.lines().map(str::trim).any(|line| {
        line.strip_prefix("laravel-rust")
            .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']))
            || line == "[dependencies.laravel-rust]"
    })
}

/// The `name` in a `Cargo.toml`'s `[package]` section, which Cargo names the binary after.
pub fn package_name(cargo: &str) -> Option<String> {
    let mut in_package = false;
    for line in cargo.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some(value) = line
            .strip_prefix("name")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='))
        else {
            continue;
        };
        let name = value.trim().trim_matches('"');
        // Becomes part of a Dockerfile, so only what Cargo itself allows in a name.
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Some(name.to_owned());
        }
        return None;
    }

    None
}

/// The Laravel Rust Dockerfile: the frontend is built with the project's package manager when
/// it has a `package.json`, then the binary is compiled and copied into a small runtime image
/// with the folders it reads while running.
///
/// `cache` names the project's Cargo caches; it must not be guessable from the repository.
pub fn laravel_rust_dockerfile(
    cargo: &str,
    files: &HashSet<String>,
    package: Option<&serde_json::Value>,
    cache: &str,
) -> Result<String, String> {
    let binary = package_name(cargo).ok_or("Cargo.toml has no valid package name")?;

    let assets = if files.contains("package.json") {
        render(include_str!("../../docker/templates/assets.Dockerfile"), files, package)
    } else {
        "FROM busybox AS assets\nRUN mkdir -p /app/public/build".to_owned()
    };
    let locked = if files.contains("Cargo.lock") { " --locked" } else { "" };

    Ok(include_str!("../../docker/templates/laravel-rust.Dockerfile")
        .replace("{{assets}}", assets.trim_end())
        .replace("{{binary}}", &binary)
        .replace("{{cache}}", cache)
        .replace("{{locked}}", locked))
}

/// How a Next.js app is built, from the `output` in its `next.config`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NextOutput {
    /// A Node server running `next start`, which works for every app.
    Server,
    /// `output: "standalone"`: only the traced server files are kept.
    Standalone,
    /// `output: "export"`: plain files, served without Node.
    Export,
}

/// Reads `output` from a `next.config` file. Only a plain string value counts: a conditional
/// such as `process.env.X ? 'standalone' : undefined` might not produce that output, so the
/// regular server build, which runs any app, is the safe choice.
pub fn next_output(next_config: &str) -> NextOutput {
    let code = without_comments(next_config);
    let mut rest = code.as_str();

    while let Some(index) = rest.find("output") {
        rest = &rest[index + "output".len()..];
        let Some(value) = rest.trim_start().strip_prefix(':').map(str::trim_start) else {
            continue;
        };
        for quote in ['"', '\'', '`'] {
            let Some((literal, after)) = value.strip_prefix(quote).and_then(|value| value.split_once(quote)) else {
                continue;
            };
            let after = after.trim_start();
            if !(after.is_empty() || after.starts_with([',', '}', '\n'])) {
                continue;
            }
            match literal {
                "standalone" => return NextOutput::Standalone,
                "export" => return NextOutput::Export,
                _ => {}
            }
        }
    }

    NextOutput::Server
}

/// JavaScript source with `/* */` and `//` comments removed. Good enough for config files;
/// a `//` inside a string such as a URL also ends the line, which can only hide a match.
fn without_comments(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut rest = source;

    while let Some(start) = rest.find("/*") {
        code.push_str(&rest[..start]);
        rest = rest[start + 2..].split_once("*/").map_or("", |(_, after)| after);
    }
    code.push_str(rest);

    code.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

fn render(template: &str, files: &HashSet<String>, package: Option<&serde_json::Value>) -> String {
    let manager = PackageManager::detect(files, package);
    let name = manager.name();

    // A workspace's lockfile also lists its member packages, so install needs all of them.
    let workspace =
        files.contains("pnpm-workspace.yaml") || package.is_some_and(|package| !package["workspaces"].is_null());
    let manifests = if workspace {
        "COPY . .".to_owned()
    } else {
        let present: Vec<&str> = MANIFESTS.into_iter().filter(|file| files.contains(*file)).collect();
        format!("COPY {} ./", present.join(" "))
    };

    template
        .replace("{{manifests}}", &manifests)
        .replace("{{install}}", manager.install())
        .replace("{{build}}", &format!("{name} run build"))
        .replace("{{start}}", &format!(r#"["{name}", "start"]"#))
}

struct Checkout {
    files: HashSet<String>,
    package: Option<serde_json::Value>,
    cargo: Option<String>,
    next_output: NextOutput,
}

async fn read_checkout(checkout: &Path) -> laravel::Result<Checkout> {
    let mut files = HashSet::new();
    let mut entries = fs::read_dir(checkout).await?;

    while let Some(entry) = entries.next_entry().await? {
        files.insert(entry.file_name().to_string_lossy().into_owned());
    }

    let package = match fs::read_to_string(checkout.join("package.json")).await {
        Ok(package) => Some(serde_json::from_str(&package)?),
        Err(_) => None,
    };

    let cargo = fs::read_to_string(checkout.join("Cargo.toml")).await.ok();

    let mut next_output = NextOutput::Server;
    for name in ["next.config.js", "next.config.mjs", "next.config.ts", "next.config.cjs"] {
        if let Ok(config) = fs::read_to_string(checkout.join(name)).await {
            next_output = self::next_output(&config);
            break;
        }
    }

    Ok(Checkout {
        files,
        package,
        cargo,
        next_output,
    })
}

pub async fn detect_checkout(checkout: &Path) -> laravel::Result<Framework> {
    let Checkout {
        files, package, cargo, ..
    } = read_checkout(checkout).await?;

    detect(&files, package.as_ref(), cargo.as_deref()).ok_or_else(|| {
        laravel::Error::msg(
            "framework not recognized: add a Dockerfile, or use Laravel, Laravel Rust, Next.js, Vite, or static HTML",
        )
    })
}

/// Writes the generated Dockerfile and a default `.dockerignore`, returning the package manager
/// the build installs with, if its template installs packages at all.
pub async fn prepare(checkout: &Path, framework: Framework, cache: &str) -> laravel::Result<Option<PackageManager>> {
    let Checkout {
        files,
        package,
        cargo,
        next_output,
    } = read_checkout(checkout).await?;

    let dockerfile = match framework {
        Framework::Next => Some(next_dockerfile(next_output, &files, package.as_ref())),
        Framework::LaravelRust => {
            let cargo = cargo.ok_or_else(|| laravel::Error::msg("Cargo.toml not found"))?;
            Some(laravel_rust_dockerfile(&cargo, &files, package.as_ref(), cache).map_err(laravel::Error::msg)?)
        }
        _ => dockerfile(framework, &files, package.as_ref()),
    };
    if let Some(dockerfile) = dockerfile {
        fs::write(checkout.join(GENERATED_DOCKERFILE), dockerfile).await?;
    }

    if !fs::try_exists(checkout.join(".dockerignore")).await.unwrap_or(false) {
        fs::write(checkout.join(".dockerignore"), ".git\nnode_modules\nvendor\ntarget\n").await?;
    }

    let installs = match framework {
        Framework::LaravelRust => files.contains("package.json"),
        _ => framework
            .template()
            .is_some_and(|template| template.contains("{{install}}")),
    };

    Ok(installs.then(|| PackageManager::detect(&files, package.as_ref())))
}

fn has_dependency(package: &serde_json::Value, name: &str) -> bool {
    ["dependencies", "devDependencies"]
        .iter()
        .any(|section| package[section].get(name).is_some())
}
