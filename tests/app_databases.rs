use app::config::services::Platform;
use app::models::{EnvironmentVariable, Project, User};
use app::services::app_database;
use laravel::model::create;
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;

fn sql(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

#[laravel::test]
async fn a_project_gets_its_own_database_through_production_variables(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let project = create!(Project::factory() { slug: "kopi-db" }).await?;
    let processes = process::fake();

    app.post("/admin/projects/kopi-db/database")
        .acting_as(&user)
        .await
        .assert_redirect();

    processes.assert_ran_where(|process| {
        process
            .command()
            .starts_with("docker exec -i autodeploy-apps-db psql -U postgres")
            && sql(process).contains("CREATE ROLE app_kopi_db LOGIN PASSWORD '")
            && sql(process).contains("CREATE DATABASE app_kopi_db OWNER app_kopi_db;")
            && sql(process).starts_with("ALTER ROLE postgres PASSWORD NULL;")
    });
    assert!(
        processes
            .ran()
            .iter()
            .all(|process| !process.command().contains("PASSWORD")),
        "the password only goes in on stdin"
    );

    let project = Project::find_or_fail(project.id).await?;
    assert_eq!(project.database.as_deref(), Some("app_kopi_db"));

    let variables = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .get()
        .await?;
    assert_eq!(variables.len(), 7);
    assert!(
        variables
            .iter()
            .all(|variable| variable.production && !variable.preview)
    );
    let value = |key: &str| {
        variables
            .iter()
            .find(|variable| variable.key == key)
            .map(|variable| variable.value.to_string())
            .unwrap()
    };
    assert_eq!(value("DB_CONNECTION"), "pgsql");
    assert_eq!(value("DB_HOST"), "autodeploy-apps-db");
    assert_eq!(value("DB_DATABASE"), "app_kopi_db");
    assert_eq!(
        value("DATABASE_URL"),
        format!(
            "postgres://app_kopi_db:{}@autodeploy-apps-db:5432/app_kopi_db",
            value("DB_PASSWORD")
        )
    );

    app.post("/admin/projects/kopi-db/database")
        .acting_as(&user)
        .await
        .assert_session_has("status", "This project already has a database.");

    app.delete("/admin/projects/kopi-db/database")
        .acting_as(&user)
        .await
        .assert_redirect();
    processes.assert_ran_where(|process| {
        sql(process).contains("DROP DATABASE IF EXISTS app_kopi_db WITH (FORCE);")
            && sql(process).contains("DROP ROLE IF EXISTS app_kopi_db;")
    });
    assert!(Project::find_or_fail(project.id).await?.database.is_none());
    assert_eq!(
        EnvironmentVariable::query()
            .filter(EnvironmentVariable::project_id.eq(project.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn existing_connection_variables_are_not_overwritten(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let project = create!(Project::factory() { slug: "kopi-punya" }).await?;
    create!(EnvironmentVariable::factory() { project: &project, key: "DB_HOST", value: "db.luar.com" }).await?;
    let processes = process::fake();

    app.post("/admin/projects/kopi-punya/database")
        .acting_as(&user)
        .await
        .assert_session_has("status", "Remove the DB_HOST variable before creating a database.");
    processes.assert_nothing_ran();

    Ok(())
}

#[laravel::test]
async fn a_failed_provision_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let project = create!(Project::factory() { slug: "kopi-gagal" }).await?;
    let _processes = process::fake().with("docker exec *", process::result().exit_code(1));

    app.post("/admin/projects/kopi-gagal/database")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(Project::find_or_fail(project.id).await?.database.is_none());
    assert_eq!(EnvironmentVariable::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn deleting_a_project_drops_its_database(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Project::factory() { slug: "kopi-hapus", database: "app_kopi_hapus" }).await?;
    let _http = laravel::http::client::fake();
    let processes = process::fake();

    app.delete("/admin/projects/kopi-hapus")
        .acting_as(&user)
        .await
        .assert_redirect();

    processes.assert_ran_where(|process| sql(process).contains("DROP DATABASE IF EXISTS app_kopi_hapus"));

    Ok(())
}

#[laravel::test]
async fn databases_are_dumped_nightly_keeping_a_week(app: Application) -> laravel::Result<()> {
    let folder = std::env::temp_dir().join(format!("autodeploy-backups-{}", laravel::str::random(8)));
    std::fs::create_dir_all(&folder)?;
    for day in 1..=8 {
        std::fs::write(folder.join(format!("2026-11-{day:02}.sql.gz")), "lama")?;
    }
    let config = laravel::config();
    let mut platform = config.section::<Platform>().clone();
    platform.apps_db_backup_path = folder.to_string_lossy().into_owned();
    let processes = process::fake().with("docker exec *", "dump");

    assert!(
        app_database::backup(&platform).await?.is_none(),
        "nothing to back up yet"
    );
    processes.assert_nothing_ran();

    create!(Project::factory() { slug: "kopi-backup", database: "app_kopi_backup" }).await?;
    let dump = app_database::backup(&platform).await?.expect("a dump was written");

    processes.assert_ran("docker exec autodeploy-apps-db sh -c 'set -o pipefail; pg_dumpall -U postgres | gzip'");
    assert_eq!(std::fs::read_to_string(&dump)?, "dump");
    let mut kept: Vec<String> = std::fs::read_dir(&folder)?
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    kept.sort();
    assert_eq!(kept.len(), 7);
    assert_eq!(kept[0], "2026-11-03.sql.gz", "the oldest dumps go first");
    assert!(kept.contains(&dump.file_name().unwrap().to_string_lossy().into_owned()));

    std::fs::remove_dir_all(&folder)?;
    let _ = app;

    Ok(())
}
