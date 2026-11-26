# Build environment for the SteamOS AppImage. Ubuntu 22.04's glibc (2.35) is older than
# SteamOS 3's, so the AppImage runs there; WebKitGTK 4.1 and GTK are bundled into it.
FROM ubuntu:22.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential curl wget file ca-certificates git pkg-config \
      libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
      libssl-dev libudev-dev libdbus-1-dev libxdo-dev patchelf xdg-utils \
      xvfb xauth dbus-x11 procps \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - && apt-get install -y nodejs && rm -rf /var/lib/apt/lists/*
RUN curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /src
