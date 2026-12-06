use app::jobs::DeployProject;
use app::models::{Deployment, DeploymentStatus, EnvironmentVariable, Project, User};
use laravel::http::client;
use laravel::model::create;
use laravel::process;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin/projects").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn adding_a_project_saves_its_variables_and_queues_its_first_deployment(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;

    app.post("/admin/projects")
        .acting_as(&user)
        .json(json!({
            "name": "Kopi Senja",
            "slug": "Kopi-Senja",
            "repo_url": "https://github.com/autodeploy/kopi-senja.git",
            "github_repo": "autodeploy/kopi-senja",
            "branch": "main",
            "framework": "vite",
            "environment": [
                { "key": "VITE_API_URL", "value": "https://api.example.com" },
                { "key": "SECRET_KEY", "value": "s3cret", "preview": false },
            ],
        }))
        .await
        .assert_redirect();

    let project = Project::first_where(Project::slug.eq("kopi-senja"))
        .await?
        .expect("project was created");
    assert_eq!(project.user_id, Some(user.id));
    assert_eq!(project.github_repo.as_deref(), Some("autodeploy/kopi-senja"));
    assert_eq!(project.framework.as_deref(), Some("vite"));

    let secret = EnvironmentVariable::first_where(EnvironmentVariable::key.eq("SECRET_KEY"))
        .await?
        .expect("variable was saved");
    assert_eq!(secret.value.as_str(), "s3cret");
    assert!(secret.production && !secret.preview);
    app.assert_database_missing("environment_variables", json!({ "value": "s3cret" }))
        .await;

    queue.assert_pushed_where::<DeployProject>(|job| {
        job.deployment.project_id == project.id && job.deployment.branch == "main"
    });

    Ok(())
}

#[laravel::test]
async fn slugs_must_be_safe_subdomains(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;

    for slug in ["kopi senja", "-kopi", "kopi_senja", "../etc", "create"] {
        app.post("/admin/projects")
            .acting_as(&user)
            .json(json!({
                "name": "Kopi",
                "slug": slug,
                "repo_url": "https://github.com/autodeploy/kopi",
                "branch": "main",
            }))
            .await
            .assert_invalid(&["slug"]);
    }

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn unsafe_input_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/admin/projects")
        .acting_as(&user)
        .json(json!({
            "name": "Kopi",
            "slug": "kopi",
            "repo_url": "--upload-pack=touch /tmp/pwned",
            "branch": "main",
            "root_directory": "../../etc",
            "output_directory": "/etc",
            "environment": [{ "key": "PATH", "value": "/tmp" }],
        }))
        .await
        .assert_invalid(&["repo_url", "root_directory", "output_directory", "environment.0.key"]);

    Ok(())
}

#[laravel::test]
async fn the_import_step_lists_repositories_from_the_github_app(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake()
        .with(
            "api.github.com/user/installations/7/repositories*",
            json!({ "repositories": [repository("kopi-senja"), repository("toko-batik")] }),
        )
        .with(
            "api.github.com/user/installations",
            json!({ "installations": [{ "id": 7, "account": { "login": "octocat", "avatar_url": null } }] }),
        );

    app.get("/admin/projects/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Import")
        .equals("installation", 7)
        .has_count("repositories", 2)
        .equals(
            "install_url",
            "https://github.com/apps/autodeploy-test/installations/new",
        );

    http.assert_sent(|request| request.has_header("authorization", "Bearer ghu_test"));

    Ok(())
}

#[laravel::test]
async fn the_configure_step_detects_the_framework_and_suggests_a_free_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Project::factory() { slug: "kopi-senja" }).await?;

    let _http = client::fake()
        .with(
            "api.github.com/repos/octocat/kopi-senja/contents/package.json*",
            r#"{"devDependencies": {"vite": "^6.0.0"}}"#,
        )
        .with(
            "api.github.com/repos/octocat/kopi-senja/contents*",
            json!([{ "name": "package.json" }, { "name": "pnpm-lock.yaml" }, { "name": "index.html" }]),
        )
        .with("api.github.com/repos/octocat/kopi-senja", repository("kopi-senja"));

    app.get("/admin/projects/create?repo=octocat/kopi-senja")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Configure")
        .equals("detected", "vite")
        .equals("package_manager", "pnpm")
        .equals("slug", "kopi-senja-2")
        .equals("source.full_name", "octocat/kopi-senja");

    Ok(())
}

#[laravel::test]
async fn deploying_a_branch_queues_a_preview(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let user = User::factory().create().await?;
    let project = Project::factory().create().await?;

    app.post(format!("/admin/projects/{}/deployments", project.slug))
        .acting_as(&user)
        .json(json!({ "branch": "fitur/menu-baru" }))
        .await
        .assert_redirect();

    queue.assert_pushed_where::<DeployProject>(|job| {
        job.deployment.branch == "fitur/menu-baru"
            && job.deployment.environment == app::models::DeploymentEnvironment::Preview
    });

    Ok(())
}

#[laravel::test]
async fn settings_can_pick_the_laravel_rust_preset_and_hide_the_showcase(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let project = Project::factory().create().await?;

    app.put(format!("/admin/projects/{}", project.slug))
        .acting_as(&user)
        .json(json!({ "name": "Kasir", "branch": "main", "framework": "laravel_rust" }))
        .await
        .assert_redirect();

    let project = Project::find_or_fail(project.id).await?;
    assert_eq!(project.framework.as_deref(), Some("laravel_rust"));
    assert!(!project.listed);

    Ok(())
}

#[laravel::test]
async fn variables_can_be_added_and_replaced_from_settings(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let project = Project::factory().create().await?;
    create!(EnvironmentVariable::factory() { project: &project, key: "API_URL", value: "old" }).await?;

    app.post(format!("/admin/projects/{}/environment-variables", project.slug))
        .acting_as(&user)
        .json(json!({ "variables": [
            { "key": "API_URL", "value": "new" },
            { "key": "DEBUG", "value": "false", "production": false },
        ] }))
        .await
        .assert_redirect();

    let variables = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .order_by(EnvironmentVariable::key)
        .get()
        .await?;
    assert_eq!(variables.len(), 2);
    assert_eq!(variables[0].key, "API_URL");
    assert_eq!(variables[0].value.as_str(), "new");
    assert!(!variables[1].production);

    Ok(())
}

#[laravel::test]
async fn deleting_a_project_removes_its_routes_and_containers(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake();
    let processes = process::fake().with("docker ps *", "app-kopi-1 kopi\napp-fitur--kopi-2 fitur--kopi\n");
    let project = create!(Project::factory() { slug: "kopi" }).await?;

    app.delete("/admin/projects/kopi")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(Project::find(project.id).await?.is_none());
    http.assert_sent(|request| request.url().ends_with("/id/showcase-kopi"));
    http.assert_sent(|request| request.url().ends_with("/id/showcase-fitur--kopi"));
    processes
        .assert_ran("docker rm --force app-kopi-1")
        .assert_ran("docker rm --force app-fitur--kopi-2");

    Ok(())
}

#[laravel::test]
async fn the_showcase_lists_only_live_production_deployments(app: Application) -> laravel::Result<()> {
    let live = create!(Project::factory() { name: "Live Project" }).await?;
    create!(Deployment::factory() { project: &live, status: DeploymentStatus::Running }).await?;

    let preview_only = create!(Project::factory() { name: "Preview Only" }).await?;
    create!(Deployment::factory() {
        project: &preview_only,
        branch: "fitur",
        status: DeploymentStatus::Running,
        environment: app::models::DeploymentEnvironment::Preview,
    })
    .await?;

    create!(Project::factory() { name: "Draft Project" }).await?;

    let hidden = create!(Project::factory() { name: "Hidden Project", listed: false }).await?;
    create!(Deployment::factory() { project: &hidden, status: DeploymentStatus::Running }).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .has_count("showcases", 1)
        .equals("showcases.0.name", "Live Project");

    Ok(())
}

fn repository(name: &str) -> serde_json::Value {
    json!({
        "id": 1,
        "name": name,
        "full_name": format!("octocat/{name}"),
        "private": true,
        "default_branch": "main",
        "clone_url": format!("https://github.com/octocat/{name}.git"),
        "html_url": format!("https://github.com/octocat/{name}"),
        "pushed_at": "2026-12-01T10:00:00Z",
        "language": "TypeScript",
    })
}

#[laravel::test]
async fn production_can_be_rolled_back_to_the_deployment_it_replaced(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let queue = queue::fake();
    let project = create!(Project::factory() { slug: "kopi" }).await?;
    let older = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Superseded,
        container_name: "app-kopi-older",
    })
    .await?;
    let previous = create!(Deployment::factory() {
        project: &project,
        status: DeploymentStatus::Superseded,
        container_name: "app-kopi-previous",
        commit_sha: "abc1234",
    })
    .await?;
    create!(Deployment::factory() { project: &project, status: DeploymentStatus::Running }).await?;

    app.post(format!("/admin/projects/kopi/deployments/{}/rollback", older.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    queue.assert_nothing_pushed();

    app.post(format!("/admin/projects/kopi/deployments/{}/rollback", previous.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    queue.assert_pushed_where::<DeployProject>(|job| {
        job.deployment.rollback_of == Some(previous.id) && job.deployment.commit_sha.as_deref() == Some("abc1234")
    });

    Ok(())
}
