#!/bin/bash
set -eu
cd "$(dirname "$0")"
app="kunpeng-tinypng.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" skills/kunpeng-tinypng/bin
cp desktop/target/release/kunpeng-tinypng "$app/Contents/MacOS/kunpeng-tinypng"
cp target/release/kunpeng-tinypng skills/kunpeng-tinypng/bin/kunpeng-tinypng
cp skills/kunpeng-tinypng/NOTICE.txt "$app/Contents/Resources/"
if [ -f desktop/assets/AppIcon.icns ]; then
  cp desktop/assets/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
fi
cat >"$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>鲲鹏轻图</string>
<key>CFBundleDisplayName</key><string>鲲鹏轻图</string>
<key>CFBundleIdentifier</key><string>si.kunpeng.tinypng</string>
<key>CFBundleExecutable</key><string>kunpeng-tinypng</string>
<key>CFBundleShortVersionString</key><string>1.0.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign -f -s - "$app"
codesign --verify --strict "$app"
codesign --verify skills/kunpeng-tinypng/bin/kunpeng-tinypng
