FROM node:22-alpine AS assets
WORKDIR /app
# npm waits five minutes on a stalled registry socket before retrying, silently, so one
# stall looks like a hung build; fail fast and retry instead, and skip audit and funding.
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    npm_config_fetch_timeout=60000 npm_config_fetch_retries=5 \
    npm_config_audit=false npm_config_fund=false
COPY . .
ARG BUILD_COMMAND="{{build}}"
RUN if [ -f package.json ]; then \
      {{install}} && sh -c "$BUILD_COMMAND"; \
    else mkdir -p public/build; fi

FROM dunglas/frankenphp:1-php8.4-alpine
RUN install-php-extensions pdo_sqlite pdo_mysql pdo_pgsql intl zip bcmath
COPY --from=composer:2 /usr/bin/composer /usr/bin/composer
WORKDIR /app
COPY . .
COPY --from=assets /app/public/build public/build
ENV SERVER_NAME=:80 APP_ENV=production APP_DEBUG=false \
    DB_CONNECTION=sqlite DB_DATABASE=/app/database/database.sqlite \
    SESSION_DRIVER=file CACHE_STORE=file QUEUE_CONNECTION=sync
# Demo data is baked into the image so every deploy starts from a fresh, seeded showcase.
# Seeders usually build data with Faker, a dev package, so dev packages are installed for
# seeding and removed in the same step: removed in a later step, they'd stay in the image.
RUN composer install --optimize-autoloader --no-interaction \
    && (cp -n .env.example .env || touch .env) \
    && touch database/database.sqlite \
    && php artisan key:generate --force \
    && php artisan migrate --seed --force \
    && composer install --no-dev --optimize-autoloader --no-interaction \
    && chown -R www-data:www-data storage bootstrap/cache database
LABEL autodeploy.port=80
EXPOSE 80
# A database from the dashboard arrives as DB_* variables at runtime, overriding the seeded
# SQLite file above, so its migrations run on start. Seeding it is left to the app.
CMD ["sh", "-c", "if [ \"$DB_CONNECTION\" != sqlite ]; then php artisan migrate --force --no-interaction || exit 1; fi; exec frankenphp run --config /etc/frankenphp/Caddyfile"]
