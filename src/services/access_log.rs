use std::collections::HashMap;
use std::io::SeekFrom;

use laravel::cache;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::config::services::Platform;
use crate::services::scale_to_zero;

/// Where Caddy writes access logs inside its container; `docker-compose.yml` mounts the folder
/// at the platform's `CADDY_ACCESS_LOG` directory.
pub const CONTAINER_LOG: &str = "/var/log/caddy/access.log";
const OFFSET_KEY: &str = "caddy:access-log:offset";
/// The log is read in pieces of this size, so memory stays small however far behind it is.
const MAX_CHUNK: u64 = 1024 * 1024;

/// A backlog bigger than this is read over the following runs.
const MAX_CHUNKS_PER_RUN: usize = 64;

/// The time on a log line, never later than now; lines without one count as now.
fn logged_at(ts: Option<f64>) -> Timestamp {
    let now = laravel::now().timestamp();
    ts.and_then(|seconds| Timestamp::from_millisecond((seconds * 1000.0) as i64).ok())
        .map_or(now, |at| at.min(now))
}

/// The subdomain label of any request to a showcase or preview, assets included, so a visitor
/// keeps its container awake. Health-check probes don't count.
pub fn visited_label(line: &str, domain: &str) -> Option<(String, Timestamp)> {
    #[derive(Deserialize)]
    struct Line {
        #[serde(default)]
        ts: Option<f64>,
        request: HostOnly,
    }
    #[derive(Deserialize)]
    struct HostOnly {
        host: String,
    }

    let line = serde_json::from_str::<Line>(line).ok()?;
    let host = line.request.host.split(':').next()?.to_ascii_lowercase();
    let label = host.strip_suffix(domain)?.strip_suffix('.')?;

    (!label.is_empty() && !label.contains('.') && !label.starts_with("hc-"))
        .then(|| (label.to_owned(), logged_at(line.ts)))
}

/// Remembers when each running showcase was last visited, from the requests Caddy logged since
/// the last run. Scale-to-zero reads these times to decide what to stop. Returns how many
/// showcases had visits.
pub async fn ingest(platform: &Platform) -> laravel::Result<usize> {
    ingest_from(&platform.caddy_access_log, &platform.domain).await
}

/// Reads the new log in `MAX_CHUNK` pieces until it has caught up, so busy minutes never leave
/// visit times lagging (and a showcase in use put to sleep).
pub async fn ingest_from(path: &str, domain: &str) -> laravel::Result<usize> {
    let mut visited = 0;
    for _ in 0..MAX_CHUNKS_PER_RUN {
        let (hosts, more) = ingest_chunk(path, domain).await?;
        visited += hosts;
        if !more {
            break;
        }
    }

    Ok(visited)
}

/// Reads at most `MAX_CHUNK` of new log. Returns the hosts visited and whether the log may
/// hold more.
async fn ingest_chunk(path: &str, domain: &str) -> laravel::Result<(usize, bool)> {
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return Ok((0, false));
    };
    let length = file.metadata().await?.len();
    let mut offset: u64 = cache::get(OFFSET_KEY).await?.unwrap_or(0);

    // A shorter file was rotated by Caddy, so it starts over.
    if length < offset {
        offset = 0;
    }

    file.seek(SeekFrom::Start(offset)).await?;
    let mut chunk = Vec::new();
    file.take(MAX_CHUNK).read_to_end(&mut chunk).await?;

    // A line Caddy is still writing is read on the next run.
    let full = chunk.len() as u64 == MAX_CHUNK;
    let Some(end) = chunk.iter().rposition(|byte| *byte == b'\n') else {
        return Ok((0, false));
    };
    let text = String::from_utf8_lossy(&chunk[..=end]);

    // Only real showcases: a made-up subdomain must not leave a cache entry behind.
    let running = scale_to_zero::running_hosts().await?;
    let mut visited: HashMap<String, Timestamp> = HashMap::new();
    for (label, at) in text.lines().filter_map(|line| visited_label(line, domain)) {
        if running.contains(&label) {
            let last = visited.entry(label).or_insert(at);
            *last = (*last).max(at);
        }
    }
    let hosts = visited.len();
    for (label, at) in visited {
        scale_to_zero::mark_visited(&label, at).await?;
    }

    cache::put(OFFSET_KEY, offset + end as u64 + 1, 365.days()).await?;

    Ok((hosts, full))
}

/// The host this app is served from, such as `deploy.example.com`.
pub fn site_host() -> String {
    let url = laravel::url::to("/");
    let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);

    rest.split('/').next().unwrap_or_default().to_owned()
}
