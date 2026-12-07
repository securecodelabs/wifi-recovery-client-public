#!/usr/bin/env bash
# Exercise the candidate client with checksum-pinned public service components.
set -euo pipefail
client=$(realpath "${1:?Pass the candidate Linux client executable}")
test -x "$client"
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
work="$root/.tools/service-contract"

fetch() {
  local name="$1" checksum="$2" url="$3"
  local file="$work/$name"
  mkdir -p "$(dirname "$file")"
  if ! printf '%s  %s\n' "$checksum" "$file" | sha256sum --check --status 2>/dev/null; then
    curl --fail --location --silent --show-error "$url" --output "$file"
  fi
  printf '%s  %s\n' "$checksum" "$file" | sha256sum --check
}

# Update version URLs and reviewed checksums together; no moving latest assets.
fetch api 845572955194388fc9e306cdcfcf7bd4293dd496b90d59bc3ff273a7f59b1e38 \
  https://github.com/securecodelabs/wifi-recovery-api-public/releases/download/v0.4.1/wifi-recovery-api-linux-amd64
fetch engine.tar.gz 7017dbdecc81778c1afe1f3b6e525516abd5e4f9a4a2fe92768b8d472d9bfa5c \
  https://github.com/securecodelabs/wifi-gpu-public/releases/download/v0.18.0/wifi-gpu-v0.18.0-linux-amd64.tar.gz
fetch converter.tar.gz 2d43977f84d725e1912fc57e37538b341c45936ab714feb1fa9ca713172b7b61 \
  https://github.com/securecodelabs/wifi-cap2hashcat-public/releases/download/v0.4.1/wifi-cap2hashcat-v0.4.1-linux-amd64.tar.gz
fetch wordlists 74bc4f9f590b0903b8abc52ad4d12f4abec28c32f69ead507117d9c870ab3c54 \
  https://github.com/securecodelabs/wifi-wordlists-public/releases/download/v0.10.2/wifi-wordlists-linux-amd64

# Reuse the deployment acceptance suite at a reviewed commit, without deployment.
fetch acceptance.py 3f51316acc725ada8a0282f6e7fe2769c835e1be0b897cd7aeaf784682405910 \
  https://raw.githubusercontent.com/securecodelabs/wifi-recovery-deploy-public/6a28533a5a99aa9490dc9fc35e2e42fdbeea98e4/tests/acceptance.py
fetch fixtures/synthetic.pcapng 9a2b4d7117ce8878f59f0195355b0f43f04ec24abbedc5c8d1b98803addda99d \
  https://raw.githubusercontent.com/securecodelabs/wifi-recovery-deploy-public/6a28533a5a99aa9490dc9fc35e2e42fdbeea98e4/tests/fixtures/synthetic.pcapng

mkdir -p "$work/engine" "$work/converter"
tar --no-same-owner -xzf "$work/engine.tar.gz" -C "$work/engine"
tar --no-same-owner -xzf "$work/converter.tar.gz" -C "$work/converter"
chmod +x "$work/api" "$work/wordlists"
python3 "$work/acceptance.py" local --client "$client" \
  --api "$work/api" --engine "$work/engine/bin/wifi-gpu" --wordlists "$work/wordlists" \
  --converter "$work/converter/bin/wifi-cap2hashcat" --synth "$work/converter/bin/wifi-capture-synth"
