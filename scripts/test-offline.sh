#!/usr/bin/env bash
# Run the test suite with the network blocked.
#
# A listener is opened on this computer's loopback address (127.0.0.1).
# The tests then run inside a separate network namespace, where that listener
# is unreachable. If the namespace is not really separate, a test can reach the
# listener and the build fails.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${root}"

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required to hold the loopback listener." >&2
  exit 1
fi
if ! command -v unshare >/dev/null 2>&1; then
  echo "unshare is required to block the network. This script does not skip that step." >&2
  exit 1
fi

port_file="$(mktemp)"
listener_pid=""
cleanup() {
  if [[ -n "${listener_pid}" ]]; then
    kill "${listener_pid}" 2>/dev/null || true
    wait "${listener_pid}" 2>/dev/null || true
  fi
  rm -f "${port_file}"
}
trap cleanup EXIT

export UMI_PORT_FILE="${port_file}"
python3 -u - <<'PY' &
import os
import socket
import time

path = os.environ["UMI_PORT_FILE"]
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.bind(("127.0.0.1", 0))
sock.listen(16)
with open(path, "w", encoding="utf-8") as handle:
    handle.write(str(sock.getsockname()[1]))
while True:
    time.sleep(3600)
PY
listener_pid=$!

port=""
for _ in $(seq 1 50); do
  if [[ -s "${port_file}" ]]; then
    port="$(tr -d '[:space:]' < "${port_file}")"
    break
  fi
  sleep 0.1
done
if [[ -z "${port}" ]]; then
  echo "The loopback listener did not start, so the network block cannot be proved." >&2
  exit 1
fi

python3 -c 'import socket, sys; socket.create_connection(("127.0.0.1", int(sys.argv[1])), 2).close()' "${port}"

if ! unshare --user --map-root-user --net true; then
  echo "Could not open a network namespace. Refusing to run the tests with the network up." >&2
  exit 1
fi

unshare --user --map-root-user --net \
  env UMI_NET_ISOLATION=1 UMI_PROBE_PORT="${port}" CARGO_NET_OFFLINE=true \
  cargo test --offline --locked --all-targets
