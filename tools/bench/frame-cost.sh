#!/bin/bash
# Custo por quadro do mapa pela régua do dono (JN2): Radeon, três rodadas, mediana, +1,5 ms.
#
#   tools/bench/frame-cost.sh SAIDA BINARIO TESTE [RODADAS]
#   tools/bench/frame-cost.sh custo.txt target/release/.../shots_lenses-... lens_cost
#
# BINARIO é o de um teste já compilado que abre o jogo por `common/shots.rs::harness`, que diz
# qual adaptador desenhou. Sem escolher o driver, o `egui_kittest` desenha por software e a medida
# não vale: por isso o roteiro oferece só o da Radeon, grava o nome do adaptador em SAIDA e
# aborta, sem deixar SAIDA, se for outro ou se o teste não disser. Espera a trava de compilação e
# não começa uma rodada com compilador ou bf-bench ocupando a máquina.
set -u
[ $# -ge 3 ] || { sed -n '4,5p' "$0"; exit 2; }
out=$(realpath -m "$1"); bin=$(realpath "$2") || exit 2; test=$3; rounds=${4:-3}
want='adapter: .*RADV'
export VK_DRIVER_FILES=${BF_VK_DRIVER:-/usr/share/vulkan/icd.d/radeon_icd.x86_64.json}
tmp=$(mktemp -d); pid=
trap '[ -n "$pid" ] && kill "$pid" 2>/dev/null; rm -rf "$tmp"' EXIT
trap 'exit 1' TERM INT
stop() { echo "ABORTADO: $1" >&2; exit 1; }
busy() { pgrep -r D,R -x 'rustc|cargo|clippy-driver|bf-bench' >/dev/null; }

exec 8>"$HOME/.cache/bf-prof/compila.lock"
flock -w 7200 8 || stop "a trava de compilação não abriu"
cd "$(dirname "$0")/../../crates/bf-client" || exit 1
{
  echo "# $test, $rounds rodadas, $(date '+%Y-%m-%d %H:%M'), commit $(git rev-parse --short HEAD)$(git diff --quiet HEAD || echo ' com mudanças')"
} > "$tmp/all"
for i in $(seq "$rounds"); do
  n=0; while busy; do n=$((n+1)); [ $n -le 360 ] || stop "a máquina não ficou livre em uma hora"; sleep 10; done
  echo "## rodada $i, $(date +%T), carga $(cut -d' ' -f1 /proc/loadavg)" >> "$tmp/all"
  "$bin" --ignored --nocapture --exact "$test" > "$tmp/run" 2>&1 8>&- &
  pid=$!
  # O adaptador aparece ao abrir a primeira janela: não se espera o fim para recusar.
  while kill -0 "$pid" 2>/dev/null && ! grep -q 'adapter: ' "$tmp/run"; do sleep 1; done
  bad=$(grep -h 'adapter: ' "$tmp/run" | grep -vE "$want" | head -1)
  [ -z "$bad" ] || stop "não é a Radeon: $bad"
  wait "$pid"; code=$?; pid=
  [ $code = 0 ] || { tail -5 "$tmp/run" >&2; stop "o teste falhou ($code)"; }
  grep -q 'adapter: ' "$tmp/run" || stop "o teste não disse o adaptador, ou não existe"
  grep 'adapter: ' "$tmp/run" | grep -qvE "$want" && stop "uma das janelas não saiu na Radeon"
  grep -oE 'adapter: .*' "$tmp/run" | sort -u >> "$tmp/all"
  grep -E '[0-9]\.[0-9]+( ms|[],])' "$tmp/run" | grep -v 'test result' >> "$tmp/all"
  busy && echo "(havia compilador ou bf-bench no fim desta rodada)" >> "$tmp/all"
done
mkdir -p "$(dirname "$out")"; mv "$tmp/all" "$out"; echo "$out"
