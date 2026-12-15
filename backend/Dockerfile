# syntax=docker/dockerfile:1

# --- Compilation -------------------------------------------------------------
FROM rust:1-slim-trixie AS build

WORKDIR /src

# Dépendances d'abord : cette couche n'est reconstruite que si Cargo.toml ou
# Cargo.lock change. Le code est vide à cette étape : l'alerte « dépendance
# inutilisée » y est coupée (sinon elle liste toutes les dépendances), puis le
# vrai Cargo.toml est remis avant la compilation du code.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo 'fn main() {}' > src/main.rs \
    && touch src/lib.rs \
    && printf '\n[lints.cargo]\nunused_dependencies = "allow"\n' >> Cargo.toml \
    && cargo build --release --locked \
    && rm -rf src

COPY Cargo.toml ./
COPY assets ./assets
COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs src/lib.rs \
    && cargo build --release --locked \
    && cp target/release/bces-dispatch-api /usr/local/bin/bces-dispatch-api

# --- Exécution ---------------------------------------------------------------
FROM debian:trixie-slim

# ca-certificates : HTTPS (Discord, Google, S3) ; tesseract : OCR des images et
# PDF scannés de la page Documents (français, anglais) ; curl : healthcheck.
RUN apt-get update \
    && apt-get upgrade -y --no-install-recommends \
    && apt-get install -y --no-install-recommends ca-certificates curl tesseract-ocr tesseract-ocr-fra tesseract-ocr-eng \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 app \
    && mkdir -p /app/data \
    && chown -R app:app /app

COPY --from=build /usr/local/bin/bces-dispatch-api /usr/local/bin/bces-dispatch-api

WORKDIR /app
USER app

ENV HOST=0.0.0.0 \
    PORT=8000 \
    OMP_THREAD_LIMIT=1 \
    LOG_FORMAT=json

EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/health > /dev/null || exit 1

# Le binaire est le PID 1 : il reçoit SIGTERM et s'arrête proprement
# (fin des requêtes en cours, tâches de fond, fermeture du pool PostgreSQL).
STOPSIGNAL SIGTERM
CMD ["bces-dispatch-api"]
