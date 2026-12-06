use laravel::prelude::*;

use crate::http::handlers::projects::{self, Variable};
use crate::models::{EnvironmentVariable, Project};

#[laravel::input]
#[validate(authenticated)]
pub struct NewVariables {
    #[validate(required, max_items(100))]
    pub variables: Vec<Variable>,
}

pub async fn store(project: Project, Valid(input): Valid<NewVariables>) -> laravel::Result<Redirect> {
    let count = input.variables.len();
    projects::save_variables(&project, input.variables).await?;

    Ok(redirect!(projects::edit, &project).with(
        "status",
        format!("{count} environment variable(s) saved. Redeploy to apply them."),
    ))
}

pub async fn destroy(project: Project, variable: EnvironmentVariable) -> laravel::Result<Redirect> {
    let key = variable.key.clone();
    variable.delete().await?;

    Ok(redirect!(projects::edit, &project).with("status", format!("{key} removed.")))
}
