#!/bin/bash
# Astra Desktop installer verification (Unix/Linux/macOS).
# Checks artifacts produced by cargo-packager 0.11 (bundle root or platform subdirs)
# and prints size and SHA-256 for reproducible release verification.

set -e

BUNDLE_DIR="target/release/bundle"
if [ ! -d "$BUNDLE_DIR" ]; then
    echo "ERROR: bundle directory not found: $BUNDLE_DIR"
    echo "Run: cargo packager --release --formats deb"
    exit 1
fi

echo "Verifying installer artifacts in $BUNDLE_DIR"
echo

FOUND=0
shopt -s nullglob
for f in \
    "$BUNDLE_DIR"/*.deb "$BUNDLE_DIR"/*.AppImage "$BUNDLE_DIR"/*.dmg "$BUNDLE_DIR"/*.rpm \
    "$BUNDLE_DIR"/deb/*.deb "$BUNDLE_DIR"/appimage/*.AppImage \
    "$BUNDLE_DIR"/dmg/*.dmg "$BUNDLE_DIR"/rpm/*.rpm; do
    if [ -f "$f" ]; then
        echo "FOUND: $f"
        echo "  Size: $(wc -c < "$f") bytes"
        if command -v sha256sum >/dev/null 2>&1; then
            echo "  SHA256: $(sha256sum "$f" | awk '{print $1}')"
        elif command -v shasum >/dev/null 2>&1; then
            echo "  SHA256: $(shasum -a 256 "$f" | awk '{print $1}')"
        fi
        FOUND=1
    fi
done

if [ "$FOUND" -eq 0 ]; then
    echo "ERROR: no installer artifacts found"
    exit 1
fi

echo
echo "Verification passed."
echo "Next steps:"
echo "  1. Install and verify astra-desktop / astra-plugin-host / astra-plugin-tools"
echo "  2. Launch astra-desktop"
