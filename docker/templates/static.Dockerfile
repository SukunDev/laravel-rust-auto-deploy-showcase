FROM caddy:2-alpine
ARG OUTPUT_DIR=.
COPY ${OUTPUT_DIR} /usr/share/caddy
LABEL autodeploy.port=80
EXPOSE 80
