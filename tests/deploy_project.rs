use std::sync::{Arc, Mutex};

use app::jobs::DeployProject;
use app::models::{Deployment, DeploymentEnvironment, DeploymentStatus, EnvironmentVariable, Project};
use laravel::http::client;
use laravel::model::create;
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;

fn fake_clone(files: &'static [(&'static str, &'static str)]) -> impl Fn(&Invocation) -> process::FakeResult {
    move |invocation: &Invocation| {
        let checkout = std::path::Path::new(invocation.arguments().last().unwrap());
        std::fs::create_dir_all(checkout).unwrap();

        for (name, contents) in files {
            std::fs::write(checkout.join(name), contents).unwrap();
        }

        process::result().output("Cloning...\n")
    }
}

// The caddy base image also exposes its admin and TLS ports, which must never be routed to...
const CADDY_IMAGE_CONFIG: &str =
    r#"{"ExposedPorts":{"2019/tcp":{},"443/tcp":{},"443/udp":{},"80/tcp":{}},"Labels":{}}"#;

fn arguments(invocation: &Invocation) -> Vec<String> {
    invocation
        .arguments()
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[laravel::test]
async fn a_static_site_is_built_run_routed_and_screenshotted(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi" }).await?;
    let previous = create!(Deployment::factory() { project: &project, status: DeploymentStatus::Running }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let http = client::fake();
    let processes = process::fake()
        .with("git clone *", fake_clone(&[("index.html", "<h1>Kopi</h1>")]))
        .with("git -C *", "abc1234\nTambah menu baru\n")
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n")
        .with(
            "docker ps *",
            format!("app-kopi-{} kopi\napp-kopi-{} kopi\n", previous.id, deployment.id),
        );

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Running);
    assert_eq!(deployment.framework.as_deref(), Some("static"));
    assert_eq!(deployment.commit_sha.as_deref(), Some("abc1234"));
    assert_eq!(deployment.commit_message.as_deref(), Some("Tambah menu baru"));
    assert_eq!(
        deployment.screenshot.as_deref(),
        Some(format!("screenshots/{}.png", deployment.id).as_str())
    );
    assert!(deployment.log.contains("Live at http://kopi.localhost:8080"));

    let container = format!("app-kopi-{}", deployment.id);
    assert_eq!(deployment.container_name.as_deref(), Some(container.as_str()));

    processes
        .assert_ran_where(|process| {
            let arguments = arguments(process);

            process.program() == "docker"
                && arguments.first().is_some_and(|argument| argument == "build")
                && arguments
                    .iter()
                    .any(|argument| argument.ends_with("Dockerfile.autodeploy"))
        })
        .assert_ran_where(|process| {
            let arguments = arguments(process);

            arguments.first().is_some_and(|argument| argument == "run")
                && arguments.contains(&format!("autodeploy.project={}", project.id))
                && arguments.contains(&"autodeploy.host=kopi".to_owned())
        })
        .assert_ran(&format!("docker rm --force app-kopi-{}", previous.id));

    let dial = format!("{container}:80");
    http.assert_sent(|request| {
        request.data()["handle"][0]["upstreams"][0]["dial"] == dial.as_str()
            && request.data()["handle"][0]["headers"]["response"]["delete"][0] == "X-Frame-Options"
    });

    let previous = Deployment::find_or_fail(previous.id).await?;
    assert_eq!(previous.status, DeploymentStatus::Superseded);

    Ok(())
}

#[laravel::test]
async fn a_branch_deploys_to_its_own_preview_without_touching_production(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi" }).await?;
    let production = create!(Deployment::factory() { project: &project, status: DeploymentStatus::Running }).await?;
    let preview = create!(Deployment::factory() {
        project: &project,
        branch: "Fitur/Menu_Baru",
        environment: DeploymentEnvironment::Preview,
    })
    .await?;

    let http = client::fake();
    let processes = process::fake()
        .with("git clone *", fake_clone(&[("index.html", "<h1>Kopi</h1>")]))
        .with("git -C *", "abc1234\n")
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n")
        .with(
            "docker ps *",
            format!(
                "app-kopi-{} kopi\napp-fitur-menu-baru--kopi-{} fitur-menu-baru--kopi\n",
                production.id, preview.id
            ),
        );

    app.job(DeployProject {
        deployment: preview.clone(),
    })
    .await
    .assert_succeeded();

    let preview = Deployment::find_or_fail(preview.id).await?;
    assert_eq!(preview.status, DeploymentStatus::Running);
    assert!(
        preview
            .log
            .contains("Live at http://fitur-menu-baru--kopi.localhost:8080")
    );

    processes
        .assert_ran_where(|process| arguments(process).contains(&"Fitur/Menu_Baru".to_owned()))
        .assert_not_ran(&format!("docker rm --force app-kopi-{}", production.id));
    http.assert_sent(|request| request.data()["match"][0]["host"][0] == "fitur-menu-baru--kopi.localhost");

    let production = Deployment::find_or_fail(production.id).await?;
    assert_eq!(production.status, DeploymentStatus::Running);

    Ok(())
}

#[laravel::test]
async fn variables_reach_the_build_through_dotenv_and_the_container_by_name(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "toko", build_command: "npm run build:demo" }).await?;
    create!(EnvironmentVariable::factory() { project: &project, key: "VITE_TITLE", value: "Toko \"Batik\"" }).await?;
    create!(EnvironmentVariable::factory() { project: &project, key: "PREVIEW_ONLY", value: "x", production: false })
        .await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let dotenv = Arc::new(Mutex::new(String::new()));
    let seen = dotenv.clone();

    let _http = client::fake();
    let processes = process::fake()
        .with(
            "git clone *",
            fake_clone(&[
                ("package.json", r#"{"devDependencies":{"vite":"^6"}}"#),
                ("index.html", ""),
            ]),
        )
        .with("git -C *", "abc1234\n")
        .with("docker build *", move |invocation: &Invocation| {
            let context = std::path::PathBuf::from(invocation.arguments().last().unwrap());
            *seen.lock().unwrap() = std::fs::read_to_string(context.join(".env")).unwrap_or_default();

            process::result()
        })
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n")
        .with("docker ps *", "");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    assert_eq!(dotenv.lock().unwrap().as_str(), "VITE_TITLE=\"Toko \\\"Batik\\\"\"\n");

    processes
        .assert_ran_where(|process| {
            let arguments = arguments(process);

            arguments.first().is_some_and(|argument| argument == "build")
                && arguments.contains(&"BUILD_COMMAND=npm run build:demo".to_owned())
        })
        .assert_ran_where(|process| {
            let arguments = arguments(process);

            arguments.first().is_some_and(|argument| argument == "run")
                && arguments.contains(&"VITE_TITLE".to_owned())
                && !arguments
                    .iter()
                    .any(|argument| argument.contains("Batik") || argument == "PREVIEW_ONLY")
        });

    Ok(())
}

#[laravel::test]
async fn a_dockerfile_reads_variables_as_build_args_without_their_values(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "custom" }).await?;
    create!(EnvironmentVariable::factory() { project: &project, key: "API_TOKEN", value: "s3cret" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let http = client::fake();
    let processes = process::fake()
        .with("git clone *", fake_clone(&[("Dockerfile", "FROM node:22-alpine\n")]))
        .with("git -C *", "abc1234\n")
        .with(
            "docker image inspect *",
            r#"{"ExposedPorts":{"80/tcp":{},"4321/tcp":{}},"Labels":{"autodeploy.port":"4321"}}"#,
        )
        .with("docker inspect *", "true\n")
        .with("docker ps *", "");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    processes.assert_ran_where(|process| {
        let arguments = arguments(process);

        arguments.first().is_some_and(|argument| argument == "build")
            && arguments
                .windows(2)
                .any(|pair| pair[0] == "--build-arg" && pair[1] == "API_TOKEN")
            && !arguments.iter().any(|argument| argument.contains("s3cret"))
    });

    let dial = format!("app-custom-{}:4321", deployment.id);
    http.assert_sent(|request| request.data()["handle"][0]["upstreams"][0]["dial"] == dial.as_str());

    Ok(())
}

#[laravel::test]
async fn a_failed_build_marks_the_deployment_failed(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "rusak" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let http = client::fake();
    let _processes = process::fake()
        .with("git clone *", fake_clone(&[("Dockerfile", "FROM scratch\n")]))
        .with("git -C *", "abc1234\n")
        .with(
            "docker build *",
            process::result().error_output("no such image\n").exit_code(1),
        );

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Failed);
    assert_eq!(deployment.framework.as_deref(), Some("dockerfile"));
    assert!(deployment.error.is_some());
    http.assert_sent_count(0);

    Ok(())
}

#[laravel::test]
async fn an_unknown_framework_fails_with_a_clear_message(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kosong" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let _processes = process::fake()
        .with("git clone *", fake_clone(&[("README.md", "# hi")]))
        .with("git -C *", "abc1234\n");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Failed);
    assert!(deployment.error.unwrap().contains("framework not recognized"));

    Ok(())
}

#[laravel::test]
async fn a_pnpm_workspace_installs_with_pnpm(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "pixelfolk" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let dockerfile = Arc::new(Mutex::new(String::new()));
    let seen = dockerfile.clone();

    let _http = client::fake();
    let _processes = process::fake()
        .with(
            "git clone *",
            fake_clone(&[
                ("package.json", r#"{"dependencies":{"next":"catalog:"}}"#),
                ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
                ("pnpm-workspace.yaml", "catalog:\n  next: ^15\n"),
            ]),
        )
        .with("git -C *", "abc1234\n")
        .with("docker build *", move |invocation: &Invocation| {
            let context = std::path::PathBuf::from(invocation.arguments().last().unwrap());
            *seen.lock().unwrap() = std::fs::read_to_string(context.join("Dockerfile.autodeploy")).unwrap();

            process::result()
        })
        .with(
            "docker image inspect *",
            r#"{"ExposedPorts":{"3000/tcp":{}},"Labels":{"autodeploy.port":"3000"}}"#,
        )
        .with("docker inspect *", "true\n")
        .with("docker ps *", "");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Running);
    assert!(deployment.log.contains("framework: next, package manager: pnpm"));

    let dockerfile = dockerfile.lock().unwrap();
    assert!(dockerfile.contains("RUN corepack enable pnpm && pnpm install --frozen-lockfile"));
    assert!(dockerfile.contains(r#"ARG BUILD_COMMAND="pnpm run build""#));
    assert!(dockerfile.contains(r#"CMD ["pnpm", "start"]"#));
    assert!(!dockerfile.contains("{{"));

    Ok(())
}

#[laravel::test]
async fn a_deploy_waits_while_another_builds_the_same_subdomain(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-antre" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;
    let processes = process::fake();

    let lock = laravel::cache::lock("deploy:kopi-antre", 1.minutes())?;
    assert!(lock.acquire().await?);

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_released();

    assert_eq!(
        Deployment::find_or_fail(deployment.id).await?.status,
        DeploymentStatus::Queued
    );
    processes.assert_nothing_ran();
    lock.release().await?;

    Ok(())
}

#[laravel::test]
async fn a_queued_deploy_is_skipped_when_a_newer_push_is_waiting(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-baru" }).await?;
    let stale = create!(Deployment::factory() { project: &project }).await?;
    let newest = create!(Deployment::factory() { project: &project }).await?;
    let processes = process::fake();

    app.job(DeployProject {
        deployment: stale.clone(),
    })
    .await
    .assert_succeeded();

    assert_eq!(
        Deployment::find_or_fail(stale.id).await?.status,
        DeploymentStatus::Superseded
    );
    assert_eq!(
        Deployment::find_or_fail(newest.id).await?.status,
        DeploymentStatus::Queued
    );
    processes.assert_nothing_ran();

    Ok(())
}

#[laravel::test]
async fn a_container_that_answers_with_502_is_retried_until_it_is_ready(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-lambat" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;
    let probe = format!("hc-{}.localhost", deployment.id);

    let http = client::fake().with(
        "127.0.0.1:8080*",
        client::sequence().push(502).push(client::failed_connection()).push(200),
    );
    let _processes = process::fake()
        .with("git clone *", fake_clone(&[("index.html", "<h1>Kopi</h1>")]))
        .with("git -C *", "abc1234\nPesan\n")
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Running, "{}", deployment.log);
    assert!(deployment.log.contains("App answers HTTP 200"));
    http.assert_sent(|request| request.has_header("host", probe.as_str()));
    http.assert_sent(|request| request.url().ends_with(&format!("/id/showcase-hc-{}", deployment.id)));

    Ok(())
}

#[laravel::test]
async fn a_container_that_crashes_while_starting_fails_the_deploy(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-mogok" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let http = client::fake();
    let _processes = process::fake()
        .with("git clone *", fake_clone(&[("index.html", "<h1>Kopi</h1>")]))
        .with("git -C *", "abc1234\nPesan\n")
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "false\n")
        .with("docker logs *", "Error: listen EADDRINUSE\n");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.status, DeploymentStatus::Failed);
    assert!(deployment.log.contains("EADDRINUSE"), "{}", deployment.log);
    http.assert_not_sent(|request| request.data()["match"][0]["host"][0] == "kopi-mogok.localhost");

    Ok(())
}

#[laravel::test]
async fn old_images_are_removed_but_the_last_production_one_is_kept_for_rollback(
    app: Application,
) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-hemat" }).await?;
    let failed = create!(Deployment::factory() { project: &project, status: DeploymentStatus::Failed }).await?;
    let older = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Superseded,
        container_name: "app-kopi-old",
    })
    .await?;
    let previous = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Running,
        container_name: "app-kopi-previous",
    })
    .await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;

    let _http = client::fake();
    let processes = process::fake()
        .with("git clone *", fake_clone(&[("index.html", "<h1>Kopi</h1>")]))
        .with("git -C *", "abc1234\nPesan\n")
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n")
        .with(
            "docker image ls *",
            format!(
                "{}\n{}\n{}\n{}\n<none>\n",
                deployment.id, previous.id, older.id, failed.id
            ),
        );

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let removed = |id: i64| {
        let image = format!("autodeploy/kopi-hemat:{id}");
        processes.ran().iter().any(|process| {
            let arguments = arguments(process);
            arguments.starts_with(&["image".to_owned(), "rm".to_owned()]) && arguments.contains(&image)
        })
    };
    assert!(removed(failed.id));
    assert!(removed(older.id));
    assert!(
        !removed(previous.id),
        "the replaced production image is kept for a rollback"
    );
    assert!(!removed(deployment.id));

    Ok(())
}

#[laravel::test]
async fn a_rollback_runs_the_old_image_again_without_building(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kopi-mundur" }).await?;
    let previous = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Superseded,
        container_name: "app-kopi-previous",
    })
    .await?;
    let rollback = create!(Deployment::factory() { project: &project, rollback_of: previous.id }).await?;

    let _http = client::fake();
    let processes = process::fake()
        .with("docker image inspect *", CADDY_IMAGE_CONFIG)
        .with("docker inspect *", "true\n");

    app.job(DeployProject {
        deployment: rollback.clone(),
    })
    .await
    .assert_succeeded();

    let rollback = Deployment::find_or_fail(rollback.id).await?;
    assert_eq!(rollback.status, DeploymentStatus::Running, "{}", rollback.log);
    processes.assert_ran(&format!(
        "docker tag autodeploy/kopi-mundur:{} autodeploy/kopi-mundur:{}",
        previous.id, rollback.id
    ));
    processes.assert_not_ran("git clone *");
    processes.assert_not_ran("docker build *");

    Ok(())
}

const LARAVEL_RUST_CARGO: &str = "[package]\nname = \"kasir\"\nversion = \"0.1.0\"\n\n[dependencies]\nlaravel-rust = { version = \"0.2\", features = [\"database-postgres\"] }\n";

#[laravel::test]
async fn a_laravel_rust_app_is_compiled_and_answers_on_its_own_address(app: Application) -> laravel::Result<()> {
    let project = create!(Project::factory() { slug: "kasir" }).await?;
    let deployment = create!(Deployment::factory() { project: &project }).await?;
    let dockerfile = Arc::new(Mutex::new(String::new()));
    let seen = dockerfile.clone();

    let http = client::fake();
    let processes = process::fake()
        .with(
            "git clone *",
            fake_clone(&[
                ("Cargo.toml", LARAVEL_RUST_CARGO),
                ("Cargo.lock", ""),
                ("package.json", r#"{"devDependencies":{"vite":"^7"}}"#),
                ("pnpm-lock.yaml", ""),
            ]),
        )
        .with("git -C *", "abc1234\n")
        .with("docker build *", move |invocation: &Invocation| {
            let context = std::path::PathBuf::from(invocation.arguments().last().unwrap());
            *seen.lock().unwrap() = std::fs::read_to_string(context.join("Dockerfile.autodeploy")).unwrap_or_default();

            process::result()
        })
        .with(
            "docker image inspect *",
            r#"{"ExposedPorts":{"8000/tcp":{}},"Labels":{"autodeploy.port":"8000"}}"#,
        )
        .with("docker inspect *", "true\n")
        .with("docker ps *", "");

    app.job(DeployProject {
        deployment: deployment.clone(),
    })
    .await
    .assert_succeeded();

    let deployment = Deployment::find_or_fail(deployment.id).await?;
    assert_eq!(deployment.framework.as_deref(), Some("laravel_rust"));
    assert!(deployment.log.contains("package manager: pnpm"));
    assert!(deployment.log.contains("without DATABASE_URL"));

    let dockerfile = dockerfile.lock().unwrap().clone();
    assert!(dockerfile.contains("RUN corepack enable pnpm && pnpm install --frozen-lockfile"));
    assert!(dockerfile.contains("cargo build --release --locked && cp target/release/kasir /usr/local/bin/app"));
    assert!(!dockerfile.contains("{{"));

    let key = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id) & EnvironmentVariable::key.eq("APP_KEY"))
        .first()
        .await?
        .expect("a key is stored for the next deploys");
    assert!(key.production && key.preview);
    assert!(key.value.as_str().starts_with("base64:"));

    processes
        .assert_ran_where(|process| {
            arguments(process).first().is_some_and(|argument| argument == "run")
                && arguments(process).contains(&"APP_URL".to_owned())
                && process
                    .env("APP_URL")
                    .is_some_and(|url| url.to_string_lossy().starts_with("http://kasir."))
                && process.env("APP_KEY").is_some_and(|value| value == key.value.as_str())
        })
        .assert_ran_where(|process| {
            arguments(process).iter().any(|argument| {
                argument.starts_with("--host-resolver-rules=MAP kasir.")
                    && argument.contains(":80 app-kasir-")
                    && argument.ends_with(":8000")
            })
        });

    // The temporary health check route hands the app its real host.
    http.assert_sent(|request| {
        request.data()["@id"]
            .as_str()
            .is_some_and(|id| id.starts_with("showcase-hc-"))
            && request.data()["handle"][0]["headers"]["request"]["set"]["Host"][0]
                .as_str()
                .is_some_and(|host| host.starts_with("kasir."))
    });

    Ok(())
}
