# For apps with `output: "standalone"` in next.config: only the traced server files reach the
# final image, instead of the whole node_modules.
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
# public/ is optional in a Next app, but the copy below needs it.
RUN sh -c "$BUILD_COMMAND" && mkdir -p public

FROM node:22-alpine
WORKDIR /app
ENV NODE_ENV=production NEXT_TELEMETRY_DISABLED=1 PORT=3000 HOSTNAME=0.0.0.0
COPY --from=build /app/.next/standalone ./
COPY --from=build /app/.next/static ./.next/static
COPY --from=build /app/public ./public
LABEL autodeploy.port=3000
EXPOSE 3000
CMD ["node", "server.js"]
