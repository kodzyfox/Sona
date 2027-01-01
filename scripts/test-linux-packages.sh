#!/usr/bin/env bash
# Run packaged binaries without installing them or using the user's session.
set -euo pipefail
trap 'echo "Linux package check failed on line $LINENO: $BASH_COMMAND" >&2' ERR
bundle="$PWD/src-tauri/target/release/bundle"
deb=("$bundle"/deb/*.deb)
image=("$bundle"/appimage/*.AppImage)
[[ ${#deb[@]} == 1 && ${#image[@]} == 1 ]]
[[ $(dpkg-deb -f "$deb" Architecture) == amd64 ]]
dpkg-deb -f "$deb" Package Version Depends Recommends
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
dpkg-deb -x "$deb" deb
"$image" --appimage-extract >/dev/null
export HOME="$tmp/home" XDG_RUNTIME_DIR="$tmp/runtime"
mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"
export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
for root in deb squashfs-root; do
  echo "Testing $root"
  export XDG_CACHE_HOME="$tmp/cache-$root"
  ls -l "$root/usr/bin/sona" "$root/usr/lib/Sona/models"
  test -x "$root/usr/bin/sona"
  for model in en-ru-uk.tzf silero_vad.onnx tinylid.bin tinypar.tpar; do
    test -s "$root/usr/lib/Sona/models/$model"
  done
  app="$PWD/$root/usr/bin/sona"
  if [[ $root == squashfs-root ]]; then app="$PWD/$root/AppRun"; fi
  timeout 45s xvfb-run -a dbus-run-session -- "$app" --self-test 2>&1 | tee "$root.log"
  grep -Fq 'Background self-test passed' "$root.log"
done
