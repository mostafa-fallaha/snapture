#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ "$(uname -s)" != Linux || "$(uname -m)" != x86_64 ]]; then
  echo "Build this release on an x86-64 Arch Linux host." >&2
  exit 1
fi

package_id="$(cargo pkgid --locked)"
version="${package_id##*[@#]}"
if [[ -n "${SNAPTURE_RELEASE_TAG:-}" && "$SNAPTURE_RELEASE_TAG" != "v$version" ]]; then
  echo "Release tag $SNAPTURE_RELEASE_TAG must match Cargo.toml version v$version." >&2
  exit 1
fi

if ! (cd models && sha256sum --check SHA256SUMS); then
  echo "Get the release OCR models using models/README.md and check their SHA-256 hashes." >&2
  exit 1
fi

if ! command -v cargo-about >/dev/null; then
  echo "Install the cargo-about build tool before packaging Snapture." >&2
  exit 1
fi

artifact_name="snapture-v${version}-arch-x86_64"
target="x86_64-unknown-linux-gnu"
dist="$repo_root/target/dist"
mkdir -p "$dist"
staging="$(mktemp -d "$dist/.release.XXXXXXXX")"
trap 'rm -rf -- "$staging"' EXIT

# Limit Cargo metadata to the release platform so license collection does not
# fetch dependencies for other operating systems.
cat > "$staging/cargo" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" == metadata ]]; then
  exec "$SNAPTURE_RELEASE_CARGO" "$@" --filter-platform "$SNAPTURE_RELEASE_TARGET"
fi
exec "$SNAPTURE_RELEASE_CARGO" "$@"
EOF
chmod +x "$staging/cargo"

about_options=()
if [[ "${CARGO_NET_OFFLINE:-}" == true ]]; then
  about_options+=(--offline)
fi

CARGO="$staging/cargo" SNAPTURE_RELEASE_CARGO="$(command -v cargo)" SNAPTURE_RELEASE_TARGET="$target" \
  cargo-about about generate --locked --fail "${about_options[@]}" \
  --features portable-release --config packaging/about.toml \
  packaging/about.hbs > "$staging/third-party-notices.txt"

SNAPTURE_RELEASE_NOTICES="$staging/third-party-notices.txt" \
  cargo build --locked --release --features portable-release --target "$target" \
    --target-dir "$repo_root/target"

install -m 755 "$repo_root/target/$target/release/snapture" "$staging/$artifact_name"
mv -fT -- "$staging/$artifact_name" "$dist/$artifact_name"
sha256sum "$dist/$artifact_name"
