#!/usr/bin/env bash
# Baixa as fotos oficiais do Beast Max e do receptor do driver web da WLMOUSE
# (gm.wlmouse.gg) para app/ui/public/oficial/. As fotos são da WLMOUSE e por isso
# não vão para o repositório; sem elas o app usa um desenho próprio do mouse.
set -euo pipefail
cd "$(dirname "$0")/../app/ui/public"
mkdir -p oficial
base="https://gm.wlmouse.gg/static/png"
# cor/variante (EID) -> arquivo no site
declare -A fotos=(
  [mouse-ff01]=Device_2552
  [mouse-ff02]=Device_FF02
  [mouse-ff03]=Device_2553
  [mouse-ff04]=Device_FF04
  [receptor]=Receiver
)
for nome in "${!fotos[@]}"; do
  destino="oficial/$nome.png"
  [[ -s "$destino" ]] && continue
  tmp="$(mktemp)"
  if curl -fsSL --max-time 30 -o "$tmp" "$base/${fotos[$nome]}.png" && [[ "$(head -c 4 "$tmp" | od -An -tx1 | tr -d ' ')" == "89504e47" ]]; then
    # a foto vem com uma sombra quase invisível cortada num retângulo; tira ela
    if command -v ffmpeg >/dev/null; then
      ffmpeg -v error -y -i "$tmp" -vf "format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lt(alpha(X,Y),48),0,alpha(X,Y))'" "$tmp.png" && mv "$tmp.png" "$tmp"
    fi
    mv "$tmp" "$destino" && chmod 644 "$destino"
    echo "ok  $destino"
  else
    rm -f "$tmp"
    echo "falhou  $nome (o app usa o desenho próprio)" >&2
  fi
done
