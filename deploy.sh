#!/usr/bin/env bash
# Build off-host. Only the runtime image and proxy configuration reach the server.
set -euo pipefail
cd "$(dirname "$0")"
host=${1:?用法: ./deploy.sh user@host}
domain=${KP_DOMAIN:-tinypng.example.com}
remote=(ssh -o ConnectTimeout=10 "$host")
# Evaluate id on the remote host.
# shellcheck disable=SC2016
arch=$("${remote[@]}" 'set -e; test "$(id -u)" = 0; command -v docker >/dev/null; docker info >/dev/null; command -v curl >/dev/null; command -v ss >/dev/null; uname -m')
case "$arch" in
 x86_64) platform=linux/amd64 ;;
 aarch64|arm64) platform=linux/arm64 ;;
 *) echo "无法识别服务器架构 $arch"; exit 1 ;;
esac
builder=kunpeng-tinypng-$$
tag=kunpeng-tinypng:$(date +%Y%m%d%H%M%S)-$$
docker buildx create --name "$builder" --driver docker-container >/dev/null
cleanup(){
 docker buildx rm "$builder" >/dev/null || true
 docker image rm "$tag" >/dev/null 2>&1 || true
}
trap cleanup EXIT
docker buildx build --builder "$builder" --platform "$platform" --load -t "$tag" .
docker save "$tag" | gzip -1 | "${remote[@]}" 'docker load'
"${remote[@]}" 'install -d -m 755 /opt/kunpeng-tinypng'
scp Caddyfile nginx.conf remote.sh "$host:/opt/kunpeng-tinypng/"
"${remote[@]}" "KP_DOMAIN='$domain' bash /opt/kunpeng-tinypng/remote.sh $tag"
curl --retry 5 --retry-delay 5 --retry-all-errors --max-time 10 -fsS "https://$domain/health"
echo ' HTTPS 验证成功'
