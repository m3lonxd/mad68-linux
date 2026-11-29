#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RULES_SRC="${SCRIPT_DIR}/68-mad68he.rules"
RULES_DST="/etc/udev/rules.d/68-mad68he.rules"

if [[ ! -r "$RULES_SRC" ]]; then
  echo "Hata: udev kural dosyasi okunamiyor: $RULES_SRC" >&2
  exit 1
fi

if [[ $EUID -ne 0 ]]; then
    echo "udev kuralı kurulumu root yetkisi gerektirir. sudo ile çalıştırın:"
    echo "  sudo $0"
    exit 1
fi

install -m 0644 "${RULES_SRC}" "${RULES_DST}"
udevadm control --reload-rules
udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
sleep 0.5

echo "udev kuralı kuruldu: ${RULES_DST}"
for f in /sys/class/hidraw/hidraw*/device/uevent; do
    if grep -q "0000373B" "$f" 2>/dev/null; then
        node="/dev/$(basename "$(dirname "$(dirname "$f")")")"
        ls -l "$node"
        if command -v getfacl >/dev/null 2>&1; then
            getfacl -p "$node" | grep -E "user:|# file" || true
        fi
    fi
done
