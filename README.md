# softwares

Programas próprios para configurar periféricos no Linux, sem depender dos sites
dos fabricantes. Cada pasta é um projeto independente (driver em Rust + janela em
Tauri/Svelte + linha de comando).

| pasta | aparelho | substitui |
|---|---|---|
| [`m30he/`](m30he) | teclado magnético G-COME / Furycube **M30 HE** (`19f5:fb28`) | driver.furycube.com |
| [`wlmouse/`](wlmouse) | mouse **WLMOUSE Beast Max** pelo receptor 8K (`36a7:a880`), cabo (`a881`) ou receptor 1K (`a882`) | gm.wlmouse.gg |

Os dois falam direto com o aparelho por `/dev/hidraw*`, gravam cada mudança na hora,
**conferem lendo de volta** e guardam um histórico para desfazer.

## Compilar

Precisa de Rust (stable), Node 20+ e as bibliotecas do Tauri 2 (WebKitGTK 4.1).
A pasta `target/` é compartilhada pelos dois projetos (`.cargo/config.toml`), então
as dependências pesadas só compilam uma vez.

```sh
# M30 HE
cd m30he/app/ui && npm install && npm run build && cd ../.. && cargo build --release

# Beast Max
cd wlmouse && ./scripts/baixar-imagens.sh     # fotos oficiais (opcional)
cd app/ui && npm install && npm run build && cd ../.. && cargo build --release
```

Os binários ficam em `target/release/`. Para usar sem `sudo`, o usuário precisa de
acesso ao `hidraw` do aparelho — uma regra do udev resolve:

```
# /etc/udev/rules.d/70-perifericos-hid.rules
KERNEL=="hidraw*", ATTRS{idVendor}=="36a7", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="19f5", TAG+="uaccess"
```

## Aviso

Projetos de engenharia reversa, sem ligação com os fabricantes. Use por sua conta.
Nomes e marcas pertencem aos donos. As fotos dos produtos não fazem parte deste
repositório: o script `wlmouse/scripts/baixar-imagens.sh` baixa do site oficial para
uso local; sem elas o app mostra um desenho próprio.

Licença MIT.
