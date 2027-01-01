# The page is built from source, the guest game lifted on the way, and then served as
# one static file. Nothing runs on the server.
FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends python3-venv g++ git && rm -rf /var/lib/apt/lists/*
RUN python3 -m venv /venv && /venv/bin/pip install --quiet py65==1.2.0
WORKDIR /strada
COPY . .
RUN /venv/bin/python web/build.py

FROM caddy:2-alpine
COPY --from=build /strada/dist/strada.html /srv/index.html
COPY Caddyfile /etc/caddy/Caddyfile
