set -euo pipefail
set -x
version=$(node -p "require('./web/package.json').version")
mkdir verified
prefix="verified/OpenBud_${version}_amd64"
cp "$BUNDLE"/deb/*"${version}"*.deb "$prefix.deb"
cp "$BUNDLE"/rpm/*"${version}"*.rpm "$prefix.rpm"
cp "$BUNDLE"/appimage/*"${version}"*.AppImage "$prefix.AppImage"
test "$(dpkg-deb -f "$prefix.deb" Version)" = "$version"
test "$(rpm -qp --queryformat '%{VERSION}' "$prefix.rpm")" = "$version"
dpkg-deb -x "$prefix.deb" deb
rpm2cpio "$prefix.rpm" | (mkdir rpm && cd rpm && cpio -id --quiet)
offset=$("$prefix.AppImage" --appimage-offset)
unsquashfs -no-progress -o "$offset" "$prefix.AppImage"
test -x squashfs-root/AppRun
for dir in deb rpm squashfs-root; do
  app="$dir/usr/bin/openbud-desktop"
  test -x "$app"
  readelf -h "$app" | grep -q 'X86-64'
  ldd "$app" > "$dir/libraries.txt"
  if grep 'not found' "$dir/libraries.txt"; then exit 1; fi
done
