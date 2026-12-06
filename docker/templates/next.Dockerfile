FROM node:22-alpine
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
ENV NODE_ENV=production PORT=3000 HOSTNAME=0.0.0.0
LABEL autodeploy.port=3000
EXPOSE 3000
CMD {{start}}
