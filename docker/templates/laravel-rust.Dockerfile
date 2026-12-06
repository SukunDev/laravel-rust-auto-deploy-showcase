# syntax=docker/dockerfile:1
{{assets}}

FROM rust:1-slim-bookworm AS build
WORKDIR /app
# Laravel Rust apps set build-dir under Cargo's home, outside the cache below; keeping it in
# the cached target folder is what lets a redeploy skip compiling every dependency again.
ENV CARGO_BUILD_BUILD_DIR=/app/target/build
COPY . .
# Cargo's downloads and compiled dependencies are kept between deploys, so a redeploy only
# compiles the app itself instead of every crate again. Each project has its own caches under
# a secret name: a build script could change files in them, and must not reach another project.
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=autodeploy-registry-{{cache}},sharing=locked \
    --mount=type=cache,target=/app/target,id=autodeploy-target-{{cache}},sharing=locked \
    cargo build --release{{locked}} && cp target/release/{{binary}} /usr/local/bin/app \
    && mkdir -p public resources/views storage

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --home /app app
WORKDIR /app
COPY --from=build /usr/local/bin/app /usr/local/bin/app
COPY --from=build /app/public ./public
COPY --from=build /app/resources/views ./resources/views
COPY --from=assets /app/public/build ./public/build
RUN mkdir -p storage bootstrap && chown -R app:app storage
USER app
ENV APP_ENV=production APP_DEBUG=false SERVER_HOST=0.0.0.0 SERVER_PORT=8000
LABEL autodeploy.port=8000
EXPOSE 8000
# Without an APP_KEY variable each start gets a fresh key, which only signs everyone out.
# Migrations run when the project has a database, before the app takes visitors.
CMD ["sh", "-c", "if [ -z \"$APP_KEY\" ]; then APP_KEY=$(app key:generate --show) && export APP_KEY; fi; if [ -n \"$DATABASE_URL\" ]; then app migrate --force || exit 1; fi; exec app"]
