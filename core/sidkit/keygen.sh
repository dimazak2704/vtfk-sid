#!/usr/bin/env bash
# Кладе сід варіанта в том місії, запускає sidkit у контейнері Rust
# і показує, що storage читає згенерований ключ із того самого тому.
set -euo pipefail

SIDKIT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
VOLUME="mission-logs"
SEED="techno-b7-gamma" # варіант 2: N = 6, 6 % 4 = 2

for name in agent storage; do
  if [[ "$(docker inspect -f '{{.State.Running}}' "$name" 2>/dev/null)" != "true" ]]; then
    echo "ERROR: container $name is not running, start core/capsule/mission.sh first" >&2
    exit 1
  fi
done

echo "==> agent writes the seed into the volume..."
docker exec agent sh -c "printf '%s\n' '$SEED' > /data/seed.txt"

# Код монтується лише для читання, а target і кеш крейтів живуть поза репозиторієм.
echo "==> Running sidkit with the mission volume..."
docker run --rm \
  -v "$VOLUME:/data" \
  -v "$SIDKIT_DIR:/src:ro" \
  -v sidkit-cargo:/usr/local/cargo/registry \
  -e CARGO_TARGET_DIR=/tmp/target \
  -w /src \
  rust:1.79 cargo run --release --locked --quiet

echo "==> storage reads the key:"
docker exec storage cat /data/sidkit.key
