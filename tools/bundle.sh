#!/bin/sh
#
#  Zoba
#  bundle.sh
#
#  Created by Ngonidzashe Mangudya on 24/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes Zoba.app, with the `zoba` command in it.
#
#   tools/bundle.sh              target/release/Zoba.app
#   tools/bundle.sh --debug      target/debug/Zoba.app, which is built faster
#   tools/bundle.sh --install    ...and puts it in the Applications folder
#
# ZOBA_SIGN_IDENTITY signs it with that identity, for other Macs. Without it,
# it is signed for this one only.
set -eu
cd "$(dirname "$0")/.."

profile=release
install=0
for arg in "$@"; do
    case "$arg" in
    --debug) profile=debug ;;
    --install) install=1 ;;
    *)
        echo "bundle: there is no option $arg" >&2
        exit 1
        ;;
    esac
done

if [ "$profile" = release ]; then
    cargo build --release --locked -p zoba-app -p zoba-cli
else
    cargo build --locked -p zoba-app -p zoba-cli
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="target/$profile/Zoba.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/bin"
cp "target/$profile/zoba-app" "$app/Contents/MacOS/Zoba"
# In a folder of its own: on a Mac `Zoba` and `zoba` are the same name.
cp "target/$profile/zoba" "$app/Contents/Resources/bin/zoba"
cp assets/icon/Zoba.icns "$app/Contents/Resources/Zoba.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>cc.antonlabs.zoba</string>
    <key>CFBundleName</key>
    <string>Zoba</string>
    <key>CFBundleDisplayName</key>
    <string>Zoba</string>
    <key>CFBundleExecutable</key>
    <string>Zoba</string>
    <key>CFBundleIconFile</key>
    <string>Zoba</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.graphics-design</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>© 2026 Codecraft Solutions</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Zoba Design</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>LSHandlerRank</key>
            <string>Owner</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>cc.antonlabs.zoba.design</string>
            </array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Pen Design</string>
            <key>CFBundleTypeRole</key>
            <string>Viewer</string>
            <key>LSHandlerRank</key>
            <string>Alternate</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>pen</string>
            </array>
        </dict>
    </array>
    <key>UTExportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key>
            <string>cc.antonlabs.zoba.design</string>
            <key>UTTypeDescription</key>
            <string>Zoba Design</string>
            <key>UTTypeConformsTo</key>
            <array>
                <string>public.text</string>
            </array>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key>
                <array>
                    <string>zob</string>
                </array>
            </dict>
        </dict>
    </array>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null

if [ -n "${ZOBA_SIGN_IDENTITY:-}" ]; then
    # What is inside first.
    codesign --force --options runtime --timestamp --sign "$ZOBA_SIGN_IDENTITY" "$app/Contents/Resources/bin/zoba"
    codesign --force --options runtime --timestamp --sign "$ZOBA_SIGN_IDENTITY" "$app"
else
    codesign --force --sign - "$app/Contents/Resources/bin/zoba" 2>/dev/null
    codesign --force --sign - "$app" 2>/dev/null
fi
codesign --verify --strict "$app"

if [ "$install" = 1 ]; then
    if [ -n "$(lsappinfo find bundleID=cc.antonlabs.zoba)" ]; then
        echo "bundle: Zoba is running. Quit it, then run this again." >&2
        exit 1
    fi
    rm -rf /Applications/Zoba.app
    ditto "$app" /Applications/Zoba.app
    app=/Applications/Zoba.app
fi
echo "$app"
