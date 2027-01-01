# Built from source in two parts that do not know each other: the server with
# lance-graph's store, and the page, for which the guest game is lifted on the way.

# The store first. It changes rarely and takes long, so it is a layer of its own.
FROM rust:1-bookworm AS server
RUN apt-get update && apt-get install -y --no-install-recommends protobuf-compiler && rm -rf /var/lib/apt/lists/*
# lance-graph looks for ndarray beside itself. The same revisions as in Cargo.toml.
RUN git init -q /lance-graph && cd /lance-graph && git fetch -q --depth 1 https://github.com/AdaWorldAPI/lance-graph a7fb593e906f53b3f8f64e6b66544a63bd9c587a && git checkout -q FETCH_HEAD
RUN git init -q /ndarray && cd /ndarray && git fetch -q --depth 1 https://github.com/AdaWorldAPI/ndarray b4e98a9eb3f8e3ea2b6492f21cf615a47177fd1b && git checkout -q FETCH_HEAD
WORKDIR /strada/server
COPY rust-toolchain.toml /strada/
COPY server/ ./
RUN cargo build --release && cp target/release/strada-server /strada-server

FROM rust:1-bookworm AS page
RUN apt-get update && apt-get install -y --no-install-recommends python3-venv g++ git && rm -rf /var/lib/apt/lists/*
RUN python3 -m venv /venv && /venv/bin/pip install --quiet py65==1.2.0
WORKDIR /strada
COPY . .
RUN /venv/bin/python web/build.py && gzip -9k dist/strada.html

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=server /strada-server /usr/local/bin/
COPY --from=page /strada/dist/strada.html /strada/dist/strada.html.gz /srv/
# Songs are kept where a volume is mounted. Without STRADA_KEY nobody can use them.
ENV STRADA_PAGE=/srv/strada.html STRADA_KEEP=/data
RUN mkdir -p /data
CMD ["strada-server"]
