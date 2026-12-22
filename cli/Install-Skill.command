#!/bin/bash
set -eu
cd "$(dirname "$0")"
src="$PWD/skills/kunpeng-tinypng"
if [[ ! -d "$src" ]]; then src="$PWD/kunpeng-tinypng"; fi
test -f "$src/SKILL.md"
test -x "$src/bin/kunpeng-tinypng"
"$src/bin/kunpeng-tinypng" --version
for root in "${CODEX_HOME:-$HOME/.codex}/skills" "$HOME/.workbuddy/skills"; do
 dest="$root/kunpeng-tinypng"
 if [[ -e "$dest" || -L "$dest" ]]; then
    if diff -qr "$src" "$dest" >/dev/null; then echo "已安装 $dest"; else echo "已有不同版本，未覆盖 $dest"; fi
    continue
 fi
 mkdir -p "$root"
 cp -R "$src" "$dest"
 echo "已安装 $dest"
done
echo "重新开启 Codex 或 WorkBuddy 会话即可使用。"
