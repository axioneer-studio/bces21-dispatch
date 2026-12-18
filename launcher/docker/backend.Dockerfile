# Image de développement du backend : le code est monté par docker-compose.dev.yml.
FROM rust:1-slim-trixie

# curl : healthcheck et dépannage ; tesseract : OCR de la page Documents, comme
# dans l'image de production (backend/Dockerfile).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl tesseract-ocr tesseract-ocr-fra tesseract-ocr-eng \
    && rm -rf /var/lib/apt/lists/* \
    && cargo install cargo-watch --locked

WORKDIR /app
