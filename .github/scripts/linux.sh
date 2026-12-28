set -euo pipefail
version=$(node -p "require('./web/package.json').version")
mkdir verified
prefix="verified/OpenBud_${version}_amd64"
cp "$BUNDLE"/deb/*.deb "$prefix.deb"
cp "$BUNDLE"/rpm/*.rpm "$prefix.rpm"
cp "$BUNDLE"/appimage/*.AppImage "$prefix.AppImage"
test "$(dpkg-deb -f "$prefix.deb" Version)" = "$version"
test "$(rpm -qp --queryformat '%{VERSION}' "$prefix.rpm")" = "$version"
dpkg-deb -x "$prefix.deb" deb
rpm2cpio "$prefix.rpm" | (mkdir rpm && cd rpm && cpio -id --quiet)
"$prefix.AppImage" --appimage-extract >/dev/null
test -x squashfs-root/AppRun
for dir in deb rpm squashfs-root; do
  app="$dir/usr/bin/openbud-desktop"
  test -x "$app"
  readelf -h "$app" | grep -q 'X86-64'
  ldd "$app" > "$dir/libraries.txt"
  if grep 'not found' "$dir/libraries.txt"; then exit 1; fi
done
