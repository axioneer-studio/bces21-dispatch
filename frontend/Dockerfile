FROM node:22-alpine AS build

WORKDIR /app

RUN apk upgrade --no-cache

COPY package.json package-lock.json ./
RUN npm install

COPY . .
ARG API_INTERNAL_BASE=http://backend:8000
ENV API_INTERNAL_BASE=${API_INTERNAL_BASE}
RUN npm run build

FROM node:22-alpine AS runtime

ENV NODE_ENV=production \
    NITRO_HOST=0.0.0.0 \
    NITRO_PORT=3000

WORKDIR /app
RUN apk upgrade --no-cache

COPY --from=build --chown=node:node /app/.output ./.output

USER node

EXPOSE 3000

# Même contrôle que docker-compose.yml : l'image lancée seule (sans le compose)
# signale aussi un serveur Nuxt bloqué. Pas de curl dans node:alpine : fetch de Node.
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD node -e "fetch('http://127.0.0.1:3000').then(r => process.exit(r.ok ? 0 : 1)).catch(() => process.exit(1))"

CMD ["node", ".output/server/index.mjs"]
