#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FIXTURES_DIR="$ROOT_DIR/tests/fixtures"
SSH_DIR="$FIXTURES_DIR/ssh"
KEY_PATH="$SSH_DIR/id_ed25519"
AUTH_KEYS_PATH="$SSH_DIR/authorized_keys"
COMPOSE_FILE="$FIXTURES_DIR/docker-compose.yml"

mkdir -p "$SSH_DIR"

if [ ! -f "$KEY_PATH" ]; then
  echo "Generating test SSH ed25519 keypair..."
  ssh-keygen -t ed25519 -N "" -f "$KEY_PATH" -C "qf-test@local" >/dev/null
  cp "$KEY_PATH.pub" "$AUTH_KEYS_PATH"
fi

echo "Starting Docker test fixtures..."
docker compose -f "$COMPOSE_FILE" up -d --build

for svc in qf-mysql80 qf-mysql84 qf-mariadb11 qf-sshd; do
  echo "Waiting for $svc to become healthy..."
  healthy=0
  for _ in $(seq 1 40); do
    status="$(docker inspect --format '{{.State.Health.Status}}' "$svc" 2>/dev/null || echo "starting")"
    if [ "$status" = "healthy" ]; then
      healthy=1
      break
    fi
    sleep 3
  done
  if [ "$healthy" -ne 1 ]; then
    echo "Error: $svc did not become healthy in time." >&2
    exit 1
  fi
  echo "  $svc is healthy."
done

for target in "qf-mysql80:mysql" "qf-mysql84:mysql" "qf-mariadb11:mariadb"; do
  container="${target%%:*}"
  client="${target##*:}"
  for seed in "$FIXTURES_DIR/seed/01_qf_test.sql" "$FIXTURES_DIR/seed/02_users.sql"; do
    echo "Applying $(basename "$seed") to $container..."
    docker exec -i "$container" "$client" -uroot -pqf_root_pass --default-character-set=utf8mb4 < "$seed"
  done
done

echo "All QueryForge Docker fixtures are up and seeded."
