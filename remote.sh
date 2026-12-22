#!/usr/bin/env bash
set -euo pipefail
cd /opt/kunpeng-tinypng
domain=${KP_DOMAIN:-tinypng.example.com}
image=$1
name=kunpeng-tinypng
proxy=kunpeng-tinypng-caddy
conf=/etc/nginx/conf.d/kunpeng-tinypng.conf
if docker inspect "$proxy" >/dev/null 2>&1; then
 mode=reload
elif command -v nginx >/dev/null && nginx -T 2>&1 | grep 'include .*/conf.d/\*.conf' >/dev/null && systemctl is-active --quiet nginx; then
 mode=nginx
 if [[ -e "$conf" ]] && ! grep -Fq 'root /var/www/kunpeng-tinypng;' "$conf"; then echo '配置文件冲突'; exit 1; fi
 if ! command -v certbot >/dev/null; then
  command -v apt-get >/dev/null || { echo '请先安装 certbot'; exit 1; }
  apt-get update
  DEBIAN_FRONTEND=noninteractive apt-get install -y certbot
 fi
 if [[ ! -e "$conf" ]] && nginx -T 2>&1 | grep -F "$domain" >/dev/null; then echo '检测到同域名配置，请检查已有站点'; exit 1; fi
elif [[ -z $(ss -Hlnt '( sport = :80 or sport = :443 )') ]]; then
 mode=caddy
 docker pull caddy:2-alpine
else
 echo '80/443 已被其他服务使用，未变更现有代理'; exit 1
fi
if docker inspect "$name" >/dev/null 2>&1; then
 docker rename "$name" "$name-old"
 docker stop "$name-old"
elif [[ -n $(ss -Hlnt 'sport = :37821') ]]; then
 echo '37821 已占用'; exit 1
fi
rollback(){
 docker rm -f "$name" >/dev/null 2>&1 || true
 if docker inspect "$name-old" >/dev/null 2>&1; then
  docker rename "$name-old" "$name"
  docker start "$name"
 fi
}
trap rollback ERR
docker run -d --name "$name" --network host --restart unless-stopped \
 --memory 320m --pids-limit 48 --cap-drop ALL --security-opt no-new-privileges \
 --log-opt max-size=5m --log-opt max-file=2 "$image"
curl -fsS --retry 5 --retry-connrefused http://127.0.0.1:37821/health
case "$mode" in
 nginx)
 mkdir -p /var/www/kunpeng-tinypng
 if [[ ! -s /etc/letsencrypt/live/$domain/fullchain.pem ]]; then
  if [[ -e "$conf" ]] && ! grep -Fq 'root /var/www/kunpeng-tinypng;' "$conf"; then echo '配置文件冲突'; rollback; exit 1; fi
  sed '/listen 443/,$d' nginx.conf | sed '$d' > "$conf"
  sed -i "s/tinypng\.example\.com/$domain/g" "$conf"
  if ! nginx -t || ! systemctl reload nginx; then rm -f "$conf"; rollback; exit 1; fi
  certbot certonly --webroot -w /var/www/kunpeng-tinypng --non-interactive --agree-tos --register-unsafely-without-email -d "$domain"
 fi
 if [[ -e "$conf" ]] && ! grep -Fq 'root /var/www/kunpeng-tinypng;' "$conf"; then echo '配置文件冲突'; rollback; exit 1; fi
 if [[ -f "$conf" ]]; then cp "$conf" previous.conf; fi
 sed "s/tinypng\.example\.com/$domain/g" nginx.conf > "$conf"
 if ! nginx -t; then
  if [[ -e previous.conf ]]; then cp previous.conf "$conf"; else rm -f "$conf"; fi
  rollback; exit 1
 fi
 systemctl reload nginx
 install -d /etc/letsencrypt/renewal-hooks/deploy
 printf '%s\n' '#!/bin/sh' 'nginx -t && systemctl reload nginx' >/etc/letsencrypt/renewal-hooks/deploy/kunpeng-tinypng
 chmod 755 /etc/letsencrypt/renewal-hooks/deploy/kunpeng-tinypng
 systemctl enable --now certbot.timer
 systemctl is-active certbot.timer
 ;;
 caddy)
 sed -i "s/tinypng\.example\.com/$domain/g" Caddyfile
 docker run -d --name "$proxy" --network host --restart unless-stopped \
 -v /opt/kunpeng-tinypng/Caddyfile:/etc/caddy/Caddyfile:ro -v kunpeng-tinypng-certs:/data -v kunpeng-tinypng-config:/config caddy:2-alpine
 ;;
 reload)
 sed -i "s/tinypng\.example\.com/$domain/g" Caddyfile
 docker start "$proxy"
 docker exec "$proxy" caddy reload --config /etc/caddy/Caddyfile
 ;;
esac
curl --retry-connrefused --resolve "$domain:443:127.0.0.1" --max-time 10 --retry 12 --retry-delay 5 -fsS "https://$domain/health"
trap - ERR
docker rm "$name-old" >/dev/null 2>&1 || true
