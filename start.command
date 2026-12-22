#!/bin/bash
cd "$(dirname "$0")" || exit 1
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/opt/anaconda3/bin:$PATH"
export KP_PORT=37822
url=http://127.0.0.1:$KP_PORT
ready() {
  [[ "$(curl --noproxy '*' -fsS --max-time 1 "$url/health" 2>/dev/null)" == ok ]] &&
    curl --noproxy '*' -fsS --max-time 2 "$url/" 2>/dev/null | grep -q 'format-option'
}
if ready; then
  open "$url/"
  exit 0
fi
./kunpeng-tinypng &
server_pid=$!
trap 'kill "$server_pid" 2>/dev/null || true' EXIT
trap 'exit 0' INT TERM HUP
for _ in {1..40}; do
  sleep 0.15
  kill -0 "$server_pid" 2>/dev/null || break
  if ready; then
    echo "鲲鹏轻图 (kunpeng-tinypng) 已启动  $url/"
    echo "使用期间请保持窗口打开，按 Control + C 停止服务。"
    open "$url/"
    wait "$server_pid"
    exit $?
  fi
done
echo "启动失败，请查看上面的错误信息。"
read -r -p '按回车键退出' _
exit 1
