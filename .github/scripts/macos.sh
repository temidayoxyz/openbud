set -euo pipefail
version=$(node -p "require('./web/package.json').version")
arch=x86_64
suffix=x64
if [[ "$TARGET" == aarch64-* ]]; then arch=arm64; suffix=aarch64; fi
mkdir verified
image="verified/OpenBud_${version}_${suffix}.dmg"
cp "$BUNDLE"/dmg/*.dmg "$image"
hdiutil verify "$image"
volume="$RUNNER_TEMP/openbud"
hdiutil attach -nobrowse -readonly -mountpoint "$volume" "$image"
trap 'hdiutil detach "$volume"' EXIT
contents="$volume/OpenBud.app/Contents"
plutil -lint "$contents/Info.plist"
test "$(plutil -extract CFBundleShortVersionString raw "$contents/Info.plist")" = "$version"
binary="$contents/MacOS/openbud-desktop"
test -x "$binary"
test "$(lipo -archs "$binary")" = "$arch"
