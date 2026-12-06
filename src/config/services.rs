use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Platform {
    /// Domain that every showcase lives under, as `{slug}.{domain}`.
    #[env("APPS_DOMAIN", default = "localhost")]
    pub domain: String,

    /// Public port Caddy listens on for showcase traffic.
    #[env("APPS_PORT", default = 8080)]
    pub port: u16,

    #[env("APPS_SCHEME", default = "http")]
    pub scheme: String,

    #[env("CADDY_ADMIN_URL", default = "http://127.0.0.1:2019")]
    pub caddy_admin_url: String,

    /// Docker network shared by Caddy and every showcase container.
    #[env("DOCKER_NETWORK", default = "autodeploy-apps")]
    pub network: String,

    #[env("BUILDS_PATH", default = "storage/builds")]
    pub builds_path: String,

    #[env("APP_MEMORY_LIMIT", default = "512m")]
    pub memory_limit: String,

    /// Headless Chrome image used to screenshot every successful deployment.
    #[env("SCREENSHOT_IMAGE", default = "zenika/alpine-chrome:latest")]
    pub screenshot_image: String,

    /// Where the platform reaches Caddy's app server to health-check a new container before
    /// routing visitors to it. Leave empty to skip the check.
    #[env("CADDY_HTTP_URL", default = "http://127.0.0.1:8080")]
    pub caddy_http_url: String,

    /// How long a new container may take to answer before the deploy fails.
    #[env("HEALTH_CHECK_SECONDS", default = 60)]
    pub health_check_seconds: u64,

    /// Docker build cache unused for this long is removed every day. A week keeps the
    /// `node_modules` layers of showcases that are redeployed often.
    #[env("BUILD_CACHE_HOURS", default = 168)]
    pub build_cache_hours: u64,

    /// Containers nobody visited for this many minutes are stopped, and started again by the
    /// next visit. Zero keeps every showcase running.
    #[env("SCALE_TO_ZERO_MINUTES", default = 0)]
    pub scale_to_zero_minutes: i64,

    /// This app as Caddy reaches it, for visits to a stopped showcase.
    #[env("WAKE_UPSTREAM", default = "host.docker.internal:8000")]
    pub wake_upstream: String,

    /// Caddy's JSON access log, read every minute to count direct visits to each showcase.
    #[env("CADDY_ACCESS_LOG", default = "storage/logs/caddy/access.log")]
    pub caddy_access_log: String,

    /// The shared Postgres container on `DOCKER_NETWORK` that holds each project's database,
    /// reached by showcases under this name.
    #[env("APPS_DB_CONTAINER", default = "autodeploy-apps-db")]
    pub apps_db_container: String,

    /// Where the nightly dump of every project database goes, one gzipped file a day.
    #[env("APPS_DB_BACKUP_PATH", default = "storage/app/backups/apps-db")]
    pub apps_db_backup_path: String,

    /// How many daily dumps to keep.
    #[env("APPS_DB_BACKUP_DAYS", default = 7)]
    pub apps_db_backup_days: usize,
}

/// The GitHub App behind "Login with GitHub", repository imports, and push webhooks.
/// Its client ID and secret are read by social login as `GITHUB_CLIENT_ID` and `GITHUB_CLIENT_SECRET`.
#[derive(Debug, Clone, Section)]
pub struct GitHub {
    #[env("GITHUB_CLIENT_ID")]
    pub client_id: Option<String>,

    #[env("GITHUB_CLIENT_SECRET")]
    pub client_secret: Option<String>,

    /// The App's public slug, as in `https://github.com/apps/{slug}`.
    #[env("GITHUB_APP_SLUG")]
    pub app_slug: Option<String>,

    #[env("GITHUB_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,

    /// Comma-separated GitHub usernames allowed into the dashboard.
    #[env("ADMIN_GITHUB_USERS", default = "")]
    pub admins: String,
}

impl GitHub {
    pub fn allows(&self, login: &str) -> bool {
        self.admins
            .split(',')
            .map(str::trim)
            .any(|admin| !admin.is_empty() && admin.eq_ignore_ascii_case(login))
    }

    pub fn install_url(&self) -> Option<String> {
        self.app_slug
            .as_ref()
            .map(|slug| format!("https://github.com/apps/{slug}/installations/new"))
    }
}

impl Platform {
    pub fn url_for(&self, host: &str) -> String {
        match (self.scheme.as_str(), self.port) {
            ("http", 80) | ("https", 443) => format!("{}://{host}.{}", self.scheme, self.domain),
            _ => format!("{}://{host}.{}:{}", self.scheme, self.domain, self.port),
        }
    }
}
