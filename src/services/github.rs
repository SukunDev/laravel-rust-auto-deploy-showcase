use std::collections::HashSet;

use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, PendingRequest};
use laravel::model::update;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::config::services::GitHub;
use crate::models::{GitHubToken, User};
use crate::services::frameworks::{self, Framework, PackageManager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installation {
    pub id: u64,
    pub account: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub id: u64,
    pub name: String,
    pub full_name: String,
    pub private: bool,
    pub default_branch: String,
    pub clone_url: String,
    pub html_url: String,
    pub pushed_at: Option<String>,
    pub language: Option<String>,
}

pub fn api(token: &str) -> PendingRequest {
    client::base_url("https://api.github.com")
        .token(token)
        .accept("application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header("user-agent", "autodeploy-platform")
        .ensure_successful()
}

/// The user's access token, refreshed first when it is about to expire.
pub async fn token(user: &mut User, config: &GitHub) -> laravel::Result<String> {
    let Some(token) = user.github_token.as_deref().cloned() else {
        return Err(laravel::Error::msg(
            "GitHub account not connected, please sign in again",
        ));
    };

    let expiring = token
        .expires_at
        .is_some_and(|at| at <= (laravel::now() + 5.minutes()).into());

    let (true, Some(refresh)) = (expiring, &token.refresh) else {
        return Ok(token.access);
    };

    let response = client::post("https://github.com/login/oauth/access_token")
        .accept_json()
        .form([
            ("client_id", config.client_id.as_deref().unwrap_or_default()),
            ("client_secret", config.client_secret.as_deref().unwrap_or_default()),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ])
        .await?;

    let body: serde_json::Value = response.json()?;

    let Some(access) = body["access_token"].as_str() else {
        return Err(laravel::Error::msg("GitHub token expired, please sign in again"));
    };

    let refreshed = GitHubToken {
        access: access.to_owned(),
        refresh: body["refresh_token"].as_str().map(str::to_owned),
        expires_at: body["expires_in"]
            .as_i64()
            .map(|seconds| (laravel::now() + seconds.seconds()).into()),
    };

    update!(user {
        github_token: refreshed.clone()
    })
    .await?;

    Ok(refreshed.access)
}

pub async fn installations(token: &str) -> laravel::Result<Vec<Installation>> {
    let body: serde_json::Value = api(token).get("/user/installations").await?.json()?;

    Ok(body["installations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|installation| {
            Some(Installation {
                id: installation["id"].as_u64()?,
                account: installation["account"]["login"].as_str()?.to_owned(),
                avatar_url: installation["account"]["avatar_url"].as_str().map(str::to_owned),
            })
        })
        .collect())
}

pub async fn repositories(token: &str, installation: u64) -> laravel::Result<Vec<Repository>> {
    #[derive(Deserialize)]
    struct Page {
        repositories: Vec<Repository>,
    }

    let mut page: Page = api(token)
        .get("/user/installations/{installation}/repositories")
        .url_parameters([("installation", installation.to_string())])
        .query([("per_page", "100")])
        .await?
        .json()?;

    page.repositories.sort_by(|a, b| b.pushed_at.cmp(&a.pushed_at));

    Ok(page.repositories)
}

pub async fn repository(token: &str, full_name: &str) -> laravel::Result<Repository> {
    let (owner, repo) = split(full_name)?;

    api(token)
        .get("/repos/{owner}/{repo}")
        .url_parameters([("owner", owner), ("repo", repo)])
        .await?
        .json()
        .map_err(Into::into)
}

/// What a repository's files say about how to build it, read through the API without a clone.
#[derive(Debug, Default)]
pub struct Detection {
    pub framework: Option<Framework>,
    /// Only for repositories with a `package.json`.
    pub package_manager: Option<PackageManager>,
}

pub async fn detect_framework(
    token: &str,
    full_name: &str,
    branch: &str,
    root: Option<&str>,
) -> laravel::Result<Detection> {
    let (owner, repo) = split(full_name)?;
    let root = root.unwrap_or_default().trim_matches('/');

    let listing: serde_json::Value = api(token)
        .get("/repos/{owner}/{repo}/contents/{+path}")
        .url_parameters([("owner", owner), ("repo", repo), ("path", root)])
        .query([("ref", branch)])
        .await?
        .json()?;

    let files: HashSet<String> = listing
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["name"].as_str().map(str::to_owned))
        .collect();

    let read = async |name: &str| -> laravel::Result<Option<String>> {
        if !files.contains(name) {
            return Ok(None);
        }
        let path = if root.is_empty() {
            name.to_owned()
        } else {
            format!("{root}/{name}")
        };
        let response = api(token)
            .get("/repos/{owner}/{repo}/contents/{+path}")
            .url_parameters([("owner", owner), ("repo", repo), ("path", &path)])
            .query([("ref", branch)])
            .accept("application/vnd.github.raw+json")
            .await?;

        Ok(response.successful().then(|| response.text().into_owned()))
    };
    let package: Option<serde_json::Value> = read("package.json")
        .await?
        .and_then(|text| serde_json::from_str(&text).ok());
    let cargo = read("Cargo.toml").await?;

    Ok(Detection {
        framework: frameworks::detect(&files, package.as_ref(), cargo.as_deref()),
        package_manager: files
            .contains("package.json")
            .then(|| PackageManager::detect(&files, package.as_ref())),
    })
}

/// Environment that authenticates `git clone` over HTTPS without putting the token
/// in the command line, where a failed clone's error message would record it.
pub fn clone_env(token: &str) -> Vec<(&'static str, String)> {
    let credentials = base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));

    vec![
        ("GIT_CONFIG_COUNT", "1".to_owned()),
        ("GIT_CONFIG_KEY_0", "http.https://github.com/.extraheader".to_owned()),
        ("GIT_CONFIG_VALUE_0", format!("Authorization: Basic {credentials}")),
    ]
}

/// Checks the `X-Hub-Signature-256` header GitHub signs every webhook delivery with.
pub fn verify_signature(secret: &str, payload: &[u8], signature: &str) -> bool {
    let Some(signature) = signature.strip_prefix("sha256=").and_then(|hex| hex::decode(hex).ok()) else {
        return false;
    };

    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };

    mac.update(payload);
    mac.verify_slice(&signature).is_ok()
}

fn split(full_name: &str) -> laravel::Result<(&str, &str)> {
    full_name
        .split_once('/')
        .ok_or_else(|| laravel::Error::msg(format!("invalid repository name: {full_name}")))
}
