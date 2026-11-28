FROM rust:1-bookworm AS rust-build
WORKDIR /app
COPY Cargo.toml ./Cargo.toml
COPY Cargo.lock ./Cargo.lock
COPY rust ./rust
COPY src/browser-worker.mjs ./src/browser-worker.mjs
COPY web ./web
RUN cargo build --release

FROM node:22-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    libasound2 libatk1.0-0 libatk-bridge2.0-0 libatspi2.0-0 libcairo2 libcups2 \
    libdbus-1-3 libdrm2 libgbm1 libglib2.0-0 libgtk-3-0 libnspr4 libnss3 \
    libpango-1.0-0 libx11-xcb1 libxcomposite1 libxdamage1 libxext6 libxfixes3 \
    libxkbcommon0 libxrandr2 libxtst6 fonts-liberation ca-certificates && \
    rm -rf /var/lib/apt/lists/*
RUN npm install --global bun@1.4.0
WORKDIR /app
COPY package.json bun.lock ./
COPY packages ./packages
RUN bun install --production
COPY --from=rust-build /app/target/release/lite-browser /usr/local/bin/lite-browser
COPY src/browser-worker.mjs src/mail-worker.ts src/outlook-worker.mjs ./src/
ENV LITE_BROWSER_HOST=0.0.0.0 LITE_BROWSER_PORT=8787 LITE_BROWSER_HOME=/data \
    MAILCASE_MAILPIT_URL=http://mailpit:8025 LITE_BROWSER_SMTP_HOST=mailpit LITE_BROWSER_SMTP_PORT=1025
EXPOSE 8787
VOLUME ["/data"]
ENTRYPOINT ["lite-browser"]
