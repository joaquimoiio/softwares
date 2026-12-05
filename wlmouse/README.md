# Beast Max — driver e configurador

Driver em Rust e aplicativo (Tauri + Svelte) para o mouse **WLMOUSE Beast Max**, pelo
receptor 8K (`36a7:a880`), pelo receptor 1K (`a882`) ou pelo cabo (`a881`). Faz o mesmo que o
site oficial `gm.wlmouse.gg`, sem navegador e sem WebHID.

## Usar

- **App**: menu → "Beast Max" (ou `wlmouse-app`). Cada mudança é gravada **na hora**,
  **conferida lendo de volta** e pode ser desfeita com **Ctrl+Z** (refazer: **Ctrl+Shift+Z**).
  - *Botões*: clique no número sobre a foto ou na lista. Pode virar clique, rolagem, DPI (+, −, trocar,
    travar enquanto segura), tecla ou atalho do teclado (é só apertar), mídia, macro ou nada.
  - *DPI*: 1 a 6 estágios, régua em escala logarítmica, cor de cada estágio, X/Y separados.
  - *Desempenho*: polling (até 8000 Hz no receptor 8K), LOD, debounce, tempo até dormir (ou nunca),
    correção de ângulo, Motion Sync, alta velocidade, turbo, ripple, angle snap, atalhos de combinação.
  - *Macros*: 4 espaços, gravação ao vivo do teclado e do mouse (tempo real, fixo ou sem espera) e
    edição de cada espera.
  - *Receptor*: luz do receptor 8K (apagada, cor fixa, respirando), cor, brilho, velocidade.
  - *Perfis e backup*: nome de cada perfil (gravado no mouse), copiar perfil, backups, exportar/abrir
    arquivo, restaurar só alguns perfis, reset de perfil e de fábrica.
  - *Teste*: taxa de atualização medida de verdade e alerta de clique duplo acidental.
- **Terminal**: `wlmouse` (sem argumentos = `status`). `wlmouse --help` lista tudo:
  `status perfil esperar set dpi ativar backup backups restaurar macros monitor bruto`.
  Exemplos: `wlmouse set polling 2000`, `wlmouse dpi 400 800 1600`, `wlmouse -p 2 set lod 0.7`.
  `--simulado` usa um mouse de mentira; `--log` mostra cada pacote.

Backups ficam em `~/.config/wlmouse/backups/`. Na primeira vez que o app vê o mouse ele salva
`original-*.json`; antes de restaurar ou resetar, salva outro automaticamente.

## Estrutura

```
crates/wlmouse-core   biblioteca: protocolo, hidraw, modelo, edições com desfazer, sessão, mouse simulado
crates/wlmouse-cli    binário `wlmouse`
app/src-tauri         binário `wlmouse-app` (janela)
app/ui                interface Svelte 5 (no navegador abre com um mouse simulado: `npm run dev`)
scripts               baixar-imagens.sh (fotos oficiais, ficam fora do git)
```

Testes: `cargo test -p wlmouse-core`. Rodam contra um mouse simulado que responde como o firmware
e conferem os pacotes byte a byte com os do site oficial.

## Protocolo

O receptor expõe 3 interfaces HID. A de comandos tem *feature reports* de 64 bytes (report ID 0,
página de uso do fabricante); a de eventos manda *input reports* com ID 4; a terceira é o mouse comum.

**Pedido** `00 00 alvo len grupo cmd dados…` · **resposta** `estado 00 alvo len grupo cmd dados…`.
O bit 7 de `cmd` indica leitura. `len` conta os bytes a partir de `dados[0]`, que é o perfil (1..3)
nos comandos por perfil. Estado `A1` = ok; `A0` = esperando o mouse (fica assim enquanto ele dorme);
acima de `A1` = repetir.

| alvo | quem |
|---|---|
| 0 | receptor (MCU principal) |
| 1 | receptor (rádio e luz) |
| 2 | mouse (pelo cabo ou repassado pelo receptor) |

| grupo · cmd (grava/lê) | o quê | dados |
|---|---|---|
| 0 · 81 | versão do firmware | — |
| 0 · 82 | variante (cor) do mouse | — |
| 0 · 83 | bateria | carregando, % |
| 0 · 05/85 | perfil ativo | 1..3 |
| 0 · 07/87 | tempo até dormir | segundos BE16, `FFFF` = nunca |
| 0 · 08/88 | debounce | 0..15 ms |
| 0 · 0D | volta o perfil ao de fábrica | perfil |
| 0 · 0E/8E | nome do perfil | até 25 bytes |
| 1 · 00/80 | polling | `08` 125 · `04` 250 · `02` 500 · `01` 1000 · `20` 2000 · `40` 4000 · `80` 8000 |
| 1 · 01/81 | tabela de DPI | n, depois X e Y em BE16 por estágio |
| 1 · 02/82 | estágio de DPI em uso | 1..n |
| 1 · 04, 09, 0A, 0B, 0D, 13 | angle snap, Motion Sync, ripple, alta velocidade, DPI X/Y, turbo | 0/1 |
| 1 · 08/88 | LOD | `87` 0,7 mm · `01` 1 mm · `02` 2 mm |
| 1 · 14/94 | correção de ângulo | −30..30 (complemento de 2) |
| 2 · 01/81 | cor de cada estágio de DPI | RGB × 6 |
| 3 · 00/80 | função de um botão | botão, 0, tipo, n, dados |
| 3 · 01/81 | atalhos de combinação | 0/1 |
| 4 · … | macros (4, globais) | lista `85`, nome `06/86`, tamanho `81`, reserva `01`, dados `03/83` em pedaços, apaga `02` |

Luz do receptor (alvo 1, grupo 2): `00/80` efeito (`0` apagada, `4` cor fixa, `5` respirando),
velocidade e cor; `02/82` brilho 0..255.

Tipos de função de botão: `00` nada · `01` botão do mouse (1 esq, 2 dir, 3 meio, 4 voltar, 5 avançar;
`10`/`11` rolagem) · `04` tecla (modificadores + uso HID) · `05` mídia (uso *Consumer* BE16) ·
`07` DPI (`01` +, `02` −, `06` trocar, `05` travar em X/Y) · `10`/`11`/`12` macro (N vezes,
enquanto segurar, liga/desliga).

Eventos da macro: `02`/`03` tecla desce/sobe, `09`/`0A` modificador, `01` máscara dos botões do
mouse, `10` roda, `20`–`23` espera em ms.

Notificações (input report 4): `01`/`04` DPI mudou, `02` perfil trocado no mouse, `03` bateria,
`06` mouse conectou/desconectou, demais = alguma configuração mudou pelo próprio mouse.

## Aviso

Engenharia reversa feita observando o comportamento do site oficial, sem ligação com a WLMOUSE.
Use por sua conta. As fotos do produto são da WLMOUSE e não fazem parte do repositório.
