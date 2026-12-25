#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: $0 chromium|firefox /path/to/output" >&2
  exit 2
fi

browser_name=$1
destination_path=$2
case "$browser_name" in
  chromium|firefox) ;;
  *)
    echo "browser must be chromium or firefox" >&2
    exit 2
    ;;
esac

script_root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
web_root=$(CDPATH= cd -- "$script_root/.." && pwd)
if [ ! -f "$web_root/pkg/friend/graphshell_friend_bg.wasm" ]; then
  echo "build the friend reader into $web_root/pkg/friend first; see README.md" >&2
  exit 1
fi
if [ ! -f "$web_root/pkg/physics/graphshell_physics_bg.wasm" ]; then
  echo "build the physics Worker into $web_root/pkg/physics first; see README.md" >&2
  exit 1
fi
mkdir -p "$destination_path"
cp "$script_root/background.js" "$destination_path/background.js"
cp "$script_root/capture-model.js" "$destination_path/capture-model.js"
cp "$script_root/page-capture.js" "$destination_path/page-capture.js"
cp "$script_root/page-worker.js" "$destination_path/page-worker.js"
cp "$script_root/follower-queue.js" "$destination_path/follower-queue.js"
cp "$script_root/action-form.js" "$destination_path/action-form.js"
cp "$script_root/resource-chunk.js" "$destination_path/resource-chunk.js"
cp "$script_root/bridge.html" "$destination_path/bridge.html"
cp "$script_root/bridge.css" "$destination_path/bridge.css"
cp "$script_root/bridge.js" "$destination_path/bridge.js"
if [ "$browser_name" = firefox ]; then
  sed 's/<graphshell-view /&data-render-backend="webgl2" /' "$script_root/graph.html" > "$destination_path/graph.html"
else
  cp "$script_root/graph.html" "$destination_path/graph.html"
fi
cp "$script_root/graph.css" "$destination_path/graph.css"
cp "$web_root/styles.css" "$destination_path/styles.css"
for font in IBMPlexSans-Regular.ttf IBMPlexMono-Regular.ttf Newsreader-Regular.ttf NotoSansMath-Regular.ttf OFL-IBMPlex.txt OFL-Newsreader.txt OFL-NotoSansMath.txt; do
  cp "$web_root/$font" "$destination_path/$font"
done
mkdir -p "$destination_path/dictionaries"
cp "$web_root/dictionaries/"*.dict "$web_root/dictionaries/LICENSE-Unicode.txt" "$destination_path/dictionaries/"
cp "$web_root/loader.js" "$destination_path/loader.js"
cp "$web_root/mount.js" "$destination_path/mount.js"
cp "$web_root/extension-profile.js" "$destination_path/extension-profile.js"
cp "$web_root/extension-keep.js" "$destination_path/extension-keep.js"
cp "$web_root/extension-pages.js" "$destination_path/extension-pages.js"
cp "$web_root/extension-smolweb.js" "$destination_path/extension-smolweb.js"
cp "$web_root/extension-device.js" "$destination_path/extension-device.js"
cp "$web_root/extension-friend.js" "$destination_path/extension-friend.js"
cp "$script_root/smolweb-services.toml" "$destination_path/smolweb-services.toml"
mkdir -p "$destination_path/pkg"
cp -R "$web_root/pkg/." "$destination_path/pkg/"
cp "$web_root/physics/worker.js" "$destination_path/pkg/physics/worker.js"
cp "$script_root/manifest.$browser_name.json" "$destination_path/manifest.json"
printf '%s\n' "$destination_path"
