FROM node:22-alpine AS assets
WORKDIR /app
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    npm_config_fetch_timeout=60000 npm_config_fetch_retries=5 \
    npm_config_audit=false npm_config_fund=false
{{manifests}}
RUN {{install}}
COPY . .
ARG BUILD_COMMAND="{{build}}"
RUN sh -c "$BUILD_COMMAND"
