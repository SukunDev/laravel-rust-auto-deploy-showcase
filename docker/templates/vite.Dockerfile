FROM node:22-alpine AS build
WORKDIR /app
# npm waits five minutes on a stalled registry socket before retrying, silently, so one
# stall looks like a hung build; fail fast and retry instead, and skip audit and funding.
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    npm_config_fetch_timeout=60000 npm_config_fetch_retries=5 \
    npm_config_audit=false npm_config_fund=false
{{manifests}}
RUN {{install}}
COPY . .
ARG BUILD_COMMAND="{{build}}"
RUN sh -c "$BUILD_COMMAND"

FROM caddy:2-alpine
ARG OUTPUT_DIR=dist
COPY --from=build /app/${OUTPUT_DIR} /usr/share/caddy
RUN printf ':80 {\n\troot * /usr/share/caddy\n\ttry_files {path} /index.html\n\tfile_server\n}\n' > /etc/caddy/Caddyfile
LABEL autodeploy.port=80
EXPOSE 80
