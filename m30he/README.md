# M30 HE — driver e configurador

Driver em Rust e aplicativo (Tauri + Svelte) para o teclado magnético **M30 HE**
(G-COME / Furycube, USB `19f5:fb28`). Substitui o site oficial `driver.furycube.com`.

## Usar

- **App**: menu → "M30 HE" (ou `m30he-app`). Tudo grava **na hora**, é **conferido lendo de volta**
  e pode ser desfeito com **Ctrl+Z** / refeito com **Ctrl+Shift+Z** (histórico no canto inferior).
- **Terminal**: `m30he` (sem argumentos = `status`). `m30he --help` lista tudo:
  `status backup restaurar exportar aplicar conferir luz cor curso desempenho mapa monitor teste guardiao bench`.
- **Guardião**: serviço do usuário `m30he-guardiao.service` (ligue pela tela *Perfis & backups*).
  Quando o teclado conecta, compara com a referência `~/.config/m30he/guardiao.json` e regrava o que mudou.

Backups e perfis ficam em `~/.config/m30he/` (`backups/`, `perfis/`). O backup do estado original
está em `backups/original-*.json`.

## Estrutura

```
crates/m30he-core   biblioteca: protocolo, transporte hidraw, modelo, sessão, guardião
crates/m30he-cli    binário `m30he`
app/src-tauri       binário `m30he-app` (janela)
app/ui              interface Svelte 5 (no navegador abre em modo simulado: `npm run dev`)
pesquisa            dumps e scripts da engenharia reversa
```

Compilar: `cd app/ui && npm install && npm run build && cd ../.. && cargo build --release`.
Testes: `cargo test` (firmware simulado + backup original como fixture) e
`cargo test -p m30he-core --test hardware -- --ignored` (no teclado; só mexe no perfil 3 e desfaz).

## Protocolo (interface HID 1, relatórios de 64 B sem report ID)

Pedido `55 sub 00 chk len lo hi 00 dados…` · resposta `AA sub 00 chk len lo hi 00 dados…`
(leitura: `chk = len+lo+hi`; escrita: `chk = soma(len,lo,hi,0,dados)`). No máximo 56 B por pacote.
Comando desconhecido responde `unknw`. Eventos espontâneos: `A0` profundidade/calibração,
`A1` perfil (byte 2), `A2` reset. **As respostas são casadas por sub+endereço**, nunca pela ordem.

| sub (lê/grava) | região | B/perfil |
|---|---|---|
| 03 | info (fw, data de build, byte 7 = tabela de keycodes) | — |
| 04 | base (byte 0 = perfil ativo; dispara evento A1) | — |
| 05/06 | bloco de configuração (luz, polling, modos) | 64 |
| 07 | mapa de fábrica | 2048 |
| 08/09 | mapa (4 camadas × 512, 3 B por tecla) | 2048 |
| 0A/0B | cor por tecla | 512 |
| 0C/0D | macros | 2048 |
| A0/A1 | curso por tecla (8 B) | 1024 |
| A2/A3 | DKS (24 B/slot) | 768 |
| A4/A5 | MT / pares RS-SOCD-OKS (6 B/slot) | 256 |
| A6/A7 | TGL (3 B/slot) | 128 |
| A8 / A9 | inicia / termina calibração | — |
| DE | cor real dos LEDs agora (128 × RGB) | — |
| EE | reset de fábrica (`55 EE 00 00 01 00 00 00 FF`) | — |

A flash **não confere endereço**: escrever além da região invade o perfil seguinte. Todo acesso
aqui é verificado contra o tamanho da região. `0x0E` (trocar perfil) não existe no firmware 1.10;
`0x5F` e `0x80–0x84` são boot/firmware e nunca são usados. Velocidade medida: ~1,2 ms por pedido,
backup completo dos 4 perfis em 0,8 s.

Bloco de configuração: `[2..3]=AA BB` · `[4]` polling (1=8000…4=1000) e tick (nibble alto) ·
`[6]` travas Win/Alt+Tab/Alt+F4 · `[7]` bit0 ultrarrápido, bit1 estabilidade, **bit3 depuração**
(liga o fluxo `A0` de profundidade), bits 5-7 anti-bounce · `[8]` efeito · `[9]` brilho ·
`[10]` 4−velocidade · `[11]` direção · `[12]` 0 = cor única · `[14..16]` RGB.

Curso (8 B): `b0 = A0|tipo_switch` · `b1 = prioridade<<4 | modo` · acionamento, RT↓, RT↑ = valor−1
em 9 bits (passo 0,01 mm) · zonas mortas em `b5>>1` e `b7>>1`.

Relatório `A0`: bytes 1–3 = keycode de fábrica da tecla (`224,0,0` = Fn), bytes 6–7 =
profundidade big-endian em 0,01 mm, byte 10 = status da calibração (255 = pronta).

Formatos de DKS, MT, TGL, RS/SOCD/OKS e macros estão documentados no código
(`crates/m30he-core/src/model/advanced.rs` e `macros.rs`).

## Bugs do driver oficial que este evita

- Fila de respostas por ordem de chegada: um evento `A1` (enviado a cada leitura do perfil ou Fn+Q/W/E)
  desloca todas as respostas seguintes; timeout de 1 s devolve resposta vazia e dessincroniza.
- Leitura-modificação-escrita concorrente do bloco de configuração (luz e logo em paralelo): uma apaga a outra.
- Depuração sempre gravada no perfil 1; cada clique de aba regrava o byte 7.
- Prioridade (SOCD) vazando para o modo da tecla; zona morta gravada com −1.
- DKS decodificado errado; MT com tempo ×10; OKS some ao regravar; slots sem limite (invadem o
  próximo perfil) e sem considerar camadas.
- Macros: atrasos deslocados de uma ação, mouse nunca gravado como mouse, 1ª macro em 0x40 confundida com "vazia".
- Ao trocar de perfil, os sliders mostram predefinições em vez dos valores reais.

## Pendências conhecidas

- LEDs 29/30 (faixa lateral, vermelho fixo): não respondem a nenhum campo conhecido; provável
  controle da "luz lateral" (Fn+G liga/desliga, Fn+T modo, Fn+R loop no seu mapa).
- Fn+Tab = reset de fábrica nas camadas 1 e 3 (o app oferece desativar).
- Macros com clique de mouse usam o tipo 3 (o site oficial nunca grava assim): conferir no teclado.
