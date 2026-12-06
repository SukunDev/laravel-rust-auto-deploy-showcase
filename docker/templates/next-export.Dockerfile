FROM node:22-alpine AS build
WORKDIR /app
# npm waits five minutes on a stalled registry socket before retrying, silently, so one
# stall looks like a hung build; fail fast and retry instead, and skip audit and funding.
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 NEXT_TELEMETRY_DISABLED=1 \
    npm_config_fetch_timeout=60000 npm_config_fetch_retries=5 \
    npm_config_audit=false npm_config_fund=false
{{manifests}}
RUN {{install}}
COPY . .
ARG BUILD_COMMAND="{{build}}"
RUN sh -c "$BUILD_COMMAND"

# `output: "export"` makes plain files in out/, so no Node process runs at all. Pages are
# written as about.html or about/index.html (with trailingSlash), and 404.html for the rest.
FROM caddy:2-alpine
ARG OUTPUT_DIR=out
COPY --from=build /app/${OUTPUT_DIR} /usr/share/caddy
RUN printf ':80 {\n\troot * /usr/share/caddy\n\ttry_files {path} {path}.html {path}/index.html\n\tfile_server\n\thandle_errors {\n\t\trewrite * /404.html\n\t\tfile_server\n\t}\n}\n' > /etc/caddy/Caddyfile
LABEL autodeploy.port=80
EXPOSE 80
