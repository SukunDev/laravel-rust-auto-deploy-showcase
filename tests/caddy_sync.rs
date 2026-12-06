use app::config::services::Platform;
use app::jobs::restore_routes;
use app::models::{Deployment, DeploymentStatus, Project};
use laravel::http::client;
use laravel::model::create;
use laravel::process;
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_the_routes_caddy_lost_are_restored(_app: Application) -> laravel::Result<()> {
    for (slug, status) in [
        ("masih-ada", DeploymentStatus::Running),
        ("hilang", DeploymentStatus::Running),
        ("lama", DeploymentStatus::Superseded),
    ] {
        let project = create!(Project::factory() { slug }).await?;
        create!(Deployment::factory() { project: &project, status, container_name: format!("app-{slug}") }).await?;
    }

    let http = client::fake()
        .with("*/id/showcase-masih-ada", 200)
        .with("*/id/showcase-*", 404)
        .with("*", 200);
    let _processes = process::fake().with("docker image inspect *", r#"{"Labels":{"autodeploy.port":"3000"}}"#);

    let config = laravel::config();
    let restored = restore_routes(config.section::<Platform>()).await?;

    assert_eq!(restored, vec!["hilang".to_owned()]);
    http.assert_sent(|request| request.data()["handle"][0]["upstreams"][0]["dial"] == "app-hilang:3000");
    http.assert_not_sent(|request| request.data()["match"][0]["host"][0] == "masih-ada.localhost");

    Ok(())
}

#[laravel::test]
async fn build_cache_unused_for_a_week_is_pruned(_app: Application) -> laravel::Result<()> {
    let processes = process::fake();

    app::console::prune_build_cache().await?;

    processes.assert_ran("docker builder prune --force --filter 'until=168h'");

    Ok(())
}
