#!/usr/bin/env bash
# Build a minimal .deb containing the release binary and docs.
# Uses dpkg-deb when available, otherwise assembles the ar archive directly.
# Usage: ./packaging/build-deb.sh [version]
set -euo pipefail

version="${1:-0.1.0}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin="$root/target/release/shapla-app"
out="$root/target/shapla_${version}_amd64.deb"

(cd "$root" && cargo build --release --workspace)

control="$root/target/deb/control"
mkdir -p "$(dirname "$control")"
cat > "$control" <<EOF
Package: shapla
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Depends: libsqlite3-0, libc6
Maintainer: Shapla contributors <noreply@example.invalid>
Description: Bangladesh intelligence terminal
 Keyboard-driven TUI for capital markets, FX, macro economy,
 geography and news. Research tooling; not investment advice.
EOF

if command -v dpkg-deb >/dev/null 2>&1; then
    stage="$root/target/deb/shapla_${version}_amd64"
    rm -rf "$stage"
    mkdir -p "$stage/DEBIAN" "$stage/usr/bin" "$stage/usr/share/doc/shapla"
    install -m 0755 "$bin" "$stage/usr/bin/shapla"
    install -m 0644 "$root/README.md" "$stage/usr/share/doc/shapla/README.md"
    cp -R "$root/docs/." "$stage/usr/share/doc/shapla/"
    cp "$control" "$stage/DEBIAN/control"
    dpkg-deb --build "$stage" "$out"
else
    # Fallback: build the standard ar archive by hand (debian-binary,
    # control.tar.gz, data.tar.gz) with no dpkg tooling.
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    mkdir -p "$tmp/data/usr/bin" "$tmp/data/usr/share/doc/shapla"
    install -m 0755 "$bin" "$tmp/data/usr/bin/shapla"
    install -m 0644 "$root/README.md" "$tmp/data/usr/share/doc/shapla/README.md"
    cp -R "$root/docs/." "$tmp/data/usr/share/doc/shapla/"
    echo "2.0" > "$tmp/debian-binary"
    (cd "$tmp/data" && tar czf "$tmp/data.tar.gz" .)
    (cd "$(dirname "$control")" && tar czf "$tmp/control.tar.gz" control)
    rm -f "$out"
    (cd "$tmp" && ar rc "$out" debian-binary control.tar.gz data.tar.gz)
fi

echo "Built $out"
