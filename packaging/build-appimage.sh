#!/usr/bin/env bash
# Builds the SteamOS AppImage inside Docker (Ubuntu 22.04), from any Linux or macOS machine.
#   packaging/build-appimage.sh            → release/retroGG-<version>-x86_64.AppImage
# Your working copy is mounted read-only; caches live in Docker volumes so rebuilds are fast.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
mkdir -p release
docker build -t retrogg-build packaging
docker run --rm --platform linux/amd64 \
  -v "$ROOT":/repo:ro \
  -v "$ROOT/release":/out \
  -v retrogg-cargo:/root/.cargo/registry \
  -v retrogg-target:/build/src-tauri/target \
  -v retrogg-npm:/root/.npm \
  -e APPIMAGE_EXTRACT_AND_RUN=1 -e NO_STRIP=true \
  retrogg-build bash -euo pipefail -c '
    mkdir -p /build && cd /build
    tar -C /repo --exclude=./node_modules --exclude=./src-tauri/target --exclude=./dist \
        --exclude=./release --exclude=./.shots -cf - . | tar -xf -
    npm ci --no-audit --no-fund
    npx tauri build --bundles appimage
    v=$(node -p "require(\"./src-tauri/tauri.conf.json\").version")
    f=$(ls src-tauri/target/release/bundle/appimage/*.AppImage | head -1)
    cp "$f" "/out/retroGG-$v-x86_64.AppImage"
    chmod +x "/out/retroGG-$v-x86_64.AppImage"
    cd /out && sha256sum "retroGG-$v-x86_64.AppImage" > "retroGG-$v-x86_64.AppImage.sha256"
    cp /build/packaging/install.sh /build/packaging/uninstall.sh /build/packaging/retrogg.png /build/STEAM_DECK.md /out/
    ls -la /out
  '
