FROM rust:1-slim-trixie

RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config ca-certificates dpkg-dev liblzma-dev xz-utils \
    libfontconfig-dev libfreetype-dev libwayland-dev libxcb1-dev \
    libxkbcommon-dev libxkbcommon-x11-dev libdbus-1-dev libglib2.0-dev libvulkan1 \
    && rm -rf /var/lib/apt/lists/*

RUN cargo install cargo-deb --version 3.8.0 --locked --root /usr/local \
    && rm -rf /usr/local/cargo/registry

WORKDIR /build
ENV HOME=/tmp CARGO_HOME=/cache
COPY build.sh /usr/local/bin/build-deb
ENTRYPOINT ["bash", "/usr/local/bin/build-deb"]
