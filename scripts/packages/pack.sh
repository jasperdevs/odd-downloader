#!/usr/bin/env bash
# Builds OddDownloader for Linux or macOS and makes what people download, and the files automatic updates use.
#
#   scripts/packages/pack.sh linux-x64|linux-arm64|osx-arm64|osx-x64 [folder for the result]
#
# Packages for Linux are made on Linux, those for macOS on a Mac. Needs the .NET SDK, Rust for that system, and
# "dotnet tool install -g vpk --version 0.0.1298", and on Linux "pip install cargo-zigbuild ziglang".
# After OddSnap's scripts/desktop/pack.sh.
#
# Without a certificate a Mac asks people to allow OddDownloader in System Settings. To sign, set MAC_SIGN_APP to the
# name of the "Developer ID Application" certificate, MAC_NOTARY_PROFILE to a notarytool profile, and MAC_KEYCHAIN when
# they are not in the usual keychain.
set -euo pipefail

rid=${1:?which system: linux-x64, linux-arm64, osx-arm64 or osx-x64}
cd "$(dirname "$0")/../.."
out=${2:-artifacts/$rid}
work=artifacts/build-$rid
version=$(sed -n 's:.*<Version>\(.*\)</Version>.*:\1:p' Directory.Build.props | head -1)
processor=${rid#*-}

rm -rf "$work"
mkdir -p "$out"
case $rid in
linux-x64) target=x86_64-unknown-linux-gnu ;;
linux-arm64) target=aarch64-unknown-linux-gnu ;;
osx-arm64) target=aarch64-apple-darwin ;;
osx-x64) target=x86_64-apple-darwin ;;
*)
    echo "OddDownloader has no package for $rid here." >&2
    exit 1
    ;;
esac
# What is in Rust. On Linux it is linked for a glibc of 2018, the oldest that .NET takes too. Otherwise it would only
# start where the system is as new as the one that builds.
build=(cargo build)
[[ $rid != linux-* ]] || build=(cargo zigbuild)
glibc=
[[ $rid != linux-* ]] || glibc=.2.27
"${build[@]}" --release --locked --quiet --manifest-path core/Cargo.toml -p odd-engine -p odddownloader --target "$target$glibc" --target-dir core/target
engines=$PWD/artifacts/engines
mkdir -p "$engines/$rid"
cp "core/target/$target/release/libodd_engine".* "$engines/$rid/"
dotnet publish src/OddDownloader.Desktop -c Release -r "$rid" --self-contained -p:DebugType=none -p:OddEngineFolder="$engines" -o "$work/publish"
# The command line, in a folder of its own: most Macs take odddownloader and OddDownloader for the same file.
mkdir -p "$work/publish/command"
cp "core/target/$target/release/odddownloader" "$work/publish/command/"

options=(--packId JasperDevs.OddDownloader --packTitle OddDownloader --packAuthors jasperdevs --mainExe OddDownloader
    --channel "$rid" --runtime "$rid" --releaseNotes docs-internal/CHANGELOG.md)

case $rid in
linux-*)
    options+=(--packDir "$work/publish" --icon src/OddDownloader.Desktop/Assets/odddownloader.png --categories 'AudioVideo;Network')
    pack=(vpk '[linux]' pack "${options[@]}")
    ;;
osx-*)
    app=$work/OddDownloader.app
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp -R "$work/publish/." "$app/Contents/MacOS/"
    # macOS gives its newest look only to programs that say they were made for it. This number is where it looks.
    vtool -set-build-version macos 12.0 26.0 -replace -output "$app/Contents/MacOS/OddDownloader" "$app/Contents/MacOS/OddDownloader"
    # On its own, so that it is signed whether or not vpk looks into this folder.
    codesign --force --options runtime --sign "${MAC_SIGN_APP:--}" ${MAC_SIGN_APP:+--timestamp} ${MAC_KEYCHAIN:+--keychain "$MAC_KEYCHAIN"} "$app/Contents/MacOS/command/odddownloader"
    cp src/OddDownloader.Desktop/Assets/odddownloader.icns "$app/Contents/Resources/"
    sed "s/@VERSION@/$version/" scripts/packages/Info.plist > "$app/Contents/Info.plist"
    # "-" signs without a certificate, so that the program runs under the same rules everywhere.
    options+=(--packDir "$app" --noInst --signAppIdentity "${MAC_SIGN_APP:--}" --signEntitlements scripts/packages/OddDownloader.entitlements)
    [ -z "${MAC_NOTARY_PROFILE:-}" ] || options+=(--notaryProfile "$MAC_NOTARY_PROFILE")
    [ -z "${MAC_KEYCHAIN:-}" ] || options+=(--keychain "$MAC_KEYCHAIN")
    pack=(vpk pack "${options[@]}")
    ;;
esac

"${pack[@]}" --packVersion "$version" --outputDir "$out"
# The same program under an older number, for the test of an update.
if [ -n "${OLD_VERSION:-}" ]; then
    "${pack[@]}" --packVersion "$OLD_VERSION" --outputDir "$out-old"
fi

case $rid in
linux-*)
    mv "$out"/*.AppImage "$out/OddDownloader-Linux-$processor.AppImage"
    ;;
osx-*)
    # The download: a disk image with OddDownloader and the Applications folder to drag it to.
    image=$out/OddDownloader-Mac-$processor.dmg
    mkdir "$work/image"
    ditto -x -k "$out"/*-Portable.zip "$work/image"
    rm "$out"/*-Portable.zip
    ln -s /Applications "$work/image/Applications"
    # Sometimes the system is still looking at the new files, and says "Resource busy".
    for try in 1 2 3 4 5; do
        hdiutil create -volname OddDownloader -srcfolder "$work/image" -fs HFS+ -format ULFO -ov "$image" && break
        [ "$try" -lt 5 ] || exit 1
        sleep $((try * 5))
    done
    if [ -n "${MAC_SIGN_APP:-}" ]; then
        codesign --sign "$MAC_SIGN_APP" --timestamp ${MAC_KEYCHAIN:+--keychain "$MAC_KEYCHAIN"} "$image"
    fi
    if [ -n "${MAC_NOTARY_PROFILE:-}" ]; then
        xcrun notarytool submit "$image" --wait --keychain-profile "$MAC_NOTARY_PROFILE" ${MAC_KEYCHAIN:+--keychain "$MAC_KEYCHAIN"}
        xcrun stapler staple "$image"
    fi
    ;;
esac

# The names of the downloads stay the same in every release, so that links to the newest one work.
full=OddDownloader-Update-$version-$rid-full.nupkg
before=$(basename "$(ls "$out"/*-full.nupkg | grep -F -- "$version" | head -1)")
if [ "$before" != "$full" ]; then
    mv "$out/$before" "$out/$full"
    sed -i.bak "s/$before/$full/g" "$out/releases.$rid.json"
    rm "$out/releases.$rid.json.bak"
fi
ls -l "$out"
