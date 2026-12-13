#!/usr/bin/env bash
set -euo pipefail

models_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/../models" && pwd)"
model_url=https://raw.githubusercontent.com/baras-app/ocr-models/2854720fdf7218273b85010d49302765476e16fc
staging="$(mktemp -d "$models_dir/.download.XXXXXXXX")"
trap 'rm -rf -- "$staging"' EXIT

for model in text-detection.rten text-recognition.rten; do
  curl --fail --location --retry 3 --output "$staging/$model" "$model_url/$model"
done

(cd "$staging" && sha256sum --check "$models_dir/SHA256SUMS")
mv -- "$staging/text-detection.rten" "$staging/text-recognition.rten" "$models_dir/"
