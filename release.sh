#!/bin/zsh
# Packs a release: ./release.sh mac        after building the Mac app
#                  ./release.sh publish    once .out/ also has the Windows setup
# The keys live outside the repository, in ~/.bubblegum-signing. Without them
# installed apps refuse the update, so back that folder up.
set -e
cd ${0:h}
source env.sh
keys=$HOME/.bubblegum-signing
out=$PWD/.out
version=$(plutil -extract version raw -o - handy/src-tauri/tauri.conf.json)
site=https://github.com/VAYNE3/bubblegum/releases/download/v$version
mac=Bubblegum-$version-mac-universal
windows=Bubblegum-$version-windows-x64-setup.exe
mkdir -p $out

sign_update() {
  (cd handy && bunx tauri signer sign -f $keys/update.key -p "" $1 >/dev/null)
}

case $1 in
mac)
  app=${2:-$CARGO_TARGET_DIR/universal-apple-darwin/release/bundle/macos/Bubblegum.app}
  # One certificate for every version, so macOS keeps the permissions it gave
  # the last one. An ad hoc signature would be a new app each time.
  security unlock-keychain -p "$(<$keys/mac.password)" $keys/mac.keychain-db
  codesign --force --options runtime --entitlements handy/src-tauri/Entitlements.plist \
    --keychain $keys/mac.keychain-db --sign "Bubblegum Signing" $app
  codesign --verify --deep --strict $app
  rm -f $out/$mac.zip $out/$mac.app.tar.gz $out/$mac.app.tar.gz.sig
  ditto -c -k --norsrc --keepParent $app $out/$mac.zip
  COPYFILE_DISABLE=1 tar -czf $out/$mac.app.tar.gz -C ${app:h} ${app:t}
  sign_update $out/$mac.app.tar.gz
  ;;
publish)
  sign_update $out/$windows
  python3 - $out/latest.json $version $site \
    $mac.app.tar.gz "$(<$out/$mac.app.tar.gz.sig)" $windows "$(<$out/$windows.sig)" <<'PY'
import datetime, json, sys
path, version, site, mac, mac_sig, win, win_sig = sys.argv[1:]
mac = {"url": f"{site}/{mac}", "signature": mac_sig}
json.dump({
    "version": version,
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {
        "darwin-aarch64": mac,
        "darwin-x86_64": mac,
        "windows-x86_64": {"url": f"{site}/{win}", "signature": win_sig},
    },
}, open(path, "w"), indent=2)
PY
  ;;
*) echo "usage: ./release.sh mac|publish" >&2; exit 2 ;;
esac
ls -la $out
