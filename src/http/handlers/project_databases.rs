use laravel::cache;
use laravel::config::Section;
use laravel::model::update;
use laravel::prelude::*;

use crate::config::services::Platform;
use crate::models::{EnvironmentVariable, Project};
use crate::services::app_database;

/// Gives the project its own Postgres database, connected through production environment
/// variables from the next deploy on. One request at a time: a second one, say from a double
/// click, would recreate the user with a password the stored variables don't have.
pub async fn store(project: Project, platform: Section<Platform>) -> laravel::Result<Redirect> {
    let created = cache::lock(&format!("project-database:{}", project.id), 2.minutes())?
        .get(async || create(project.id, &platform).await)
        .await?;

    Ok(created.unwrap_or_else(|| Redirect::back().with("status", "The database is being created.")))
}

async fn create(project_id: i64, platform: &Platform) -> laravel::Result<Redirect> {
    let mut project = Project::find_or_fail(project_id).await?;
    if project.database.is_some() {
        return Ok(Redirect::back().with("status", "This project already has a database."));
    }

    let taken: Vec<String> = EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .get()
        .await?
        .into_iter()
        .filter(|variable| app_database::VARIABLES.contains(&variable.key.as_str()))
        .map(|variable| variable.key)
        .collect();
    if !taken.is_empty() {
        return Ok(Redirect::back().with(
            "status",
            format!("Remove the {} variable before creating a database.", taken.join(", ")),
        ));
    }

    match app_database::provision(platform, &project).await {
        Ok(name) => {
            update!(project { database: Some(name) }).await?;
            Ok(Redirect::back().with("status", "Database created. Redeploy so the app uses it."))
        }
        Err(error) => {
            // Leave nothing half made, so trying again starts clean.
            forget(&project).await?;
            tracing::error!(project = %project.slug, %error, "could not create a project database");
            Ok(Redirect::back().with(
                "status",
                "Could not create the database. Make sure the platform database container is running (docker compose up -d).",
            ))
        }
    }
}

/// Drops the project's database with all its data, and removes its connection variables.
pub async fn destroy(mut project: Project, platform: Section<Platform>) -> laravel::Result<Redirect> {
    let Some(name) = project.database.clone() else {
        return Ok(Redirect::back());
    };

    app_database::drop(&platform, &name).await?;
    forget(&project).await?;
    update!(project { database: None }).await?;

    Ok(Redirect::back().with("status", "Database dropped. Redeploy so the app stops using it."))
}

/// Removes the connection variables a database added.
pub async fn forget(project: &Project) -> laravel::Result<()> {
    for variable in EnvironmentVariable::query()
        .filter(EnvironmentVariable::project_id.eq(project.id))
        .get()
        .await?
        .into_iter()
        .filter(|variable| app_database::VARIABLES.contains(&variable.key.as_str()))
    {
        variable.delete().await?;
    }

    Ok(())
}
