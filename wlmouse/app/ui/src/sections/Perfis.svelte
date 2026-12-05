<script lang="ts">
  import { app, acao, avisar, nomePerfil, gravarNome, ativarPerfil } from "../lib/state.svelte";
  import { call } from "../lib/api";
  import { NOMES_LIGACAO, fmtDpi } from "../lib/util";
  import Modal from "../components/Modal.svelte";
  import type { Backup, ItemBackup, Perfil } from "../lib/types";

  // ---------------------------------------------------------------- perfis
  let editandoNome = $state<number | null>(null);
  let nomeTmp = $state("");
  function comecarNome(i: number) {
    editandoNome = i;
    nomeTmp = app.nomes[i] ?? "";
  }
  async function salvarNome() {
    const i = editandoNome;
    editandoNome = null;
    if (i === null || nomeTmp.trim() === (app.nomes[i] ?? "")) return;
    await gravarNome(i, nomeTmp);
  }

  function resumo(p: Perfil | null): string {
    if (!p) return "não lido";
    const dpi = p.estagios[p.dpi_ativo];
    return `${p.polling} Hz · ${dpi ? fmtDpi(dpi) : "—"} DPI · ${p.estagios.length} estágios · LOD ${String(p.lod).replace(".", ",")} mm`;
  }

  let copiar = $state<{ de: number; para: number } | null>(null);
  async function fazerCopia() {
    if (!copiar) return;
    const { de, para } = copiar;
    copiar = null;
    await acao("copiar_perfil", { de, para }, `${nomePerfil(de)} copiado para o ${nomePerfil(para)}`);
    app.perfis[para] = await call<Perfil>("perfil", { perfil: para }).catch(() => app.perfis[para]);
  }

  let resetar = $state<number | null>(null);
  async function fazerReset() {
    if (resetar === null) return;
    const p = resetar;
    resetar = null;
    await acao("reset_perfil", { perfil: p }, `${nomePerfil(p)} voltou ao de fábrica (backup salvo antes)`);
    carregarBackups();
  }

  // ---------------------------------------------------------------- backups
  let backups = $state<ItemBackup[]>([]);
  let pasta = $state("");
  async function carregarBackups() {
    const r = await call<{ pasta: string; lista: ItemBackup[] }>("backups").catch(() => null);
    if (r) {
      backups = r.lista;
      pasta = r.pasta;
    }
  }
  $effect(() => {
    carregarBackups();
  });

  async function salvarBackup() {
    const r = await acao<{ caminho: string }>("backup_agora", { etiqueta: "manual" }, "Backup salvo");
    if (r) carregarBackups();
  }
  async function exportar() {
    const r = await acao<{ caminho: string } | null>("exportar");
    if (r) avisar("ok", "Arquivo exportado", r.caminho);
    carregarBackups();
  }

  // restaurar: abre o backup, mostra o que tem e deixa escolher os perfis
  let restaurando = $state<{ caminho: string; b: Backup; perfis: boolean[] } | null>(null);
  async function abrirBackup(caminho: string) {
    try {
      const b = await call<Backup>("ler_backup", { caminho });
      restaurando = { caminho, b, perfis: b.perfis.map(() => true) };
    } catch (e) {
      avisar("erro", "Não deu para abrir o arquivo", String(e), 6000);
    }
  }
  async function importar() {
    const c = await call<string | null>("escolher_arquivo").catch(() => null);
    if (c) abrirBackup(c);
  }
  async function fazerRestauro() {
    if (!restaurando) return;
    const { caminho, perfis } = restaurando;
    const todos = perfis.every(Boolean);
    const lista = perfis.map((v, i) => (v ? i : -1)).filter((i) => i >= 0);
    restaurando = null;
    if (!lista.length) return;
    const r = await acao("restaurar", { caminho, perfis: todos ? null : lista }, todos ? "Backup restaurado" : `Perfis ${lista.map((i) => i + 1).join(", ")} restaurados`);
    if (r) {
      for (let p = 0; p < app.perfis.length; p++) app.perfis[p] = await call<Perfil>("perfil", { perfil: p }).catch(() => app.perfis[p]);
      app.nomes = await call<string[]>("nomes").catch(() => app.nomes);
      app.receptor = await call("receptor").catch(() => app.receptor);
    }
    carregarBackups();
  }

  function quando(iso: string | null): string {
    if (!iso) return "—";
    const d = new Date(iso.replace(" ", "T"));
    if (isNaN(+d)) return iso;
    return d.toLocaleString("pt-BR", { day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
  }
  const ETIQUETAS: Record<string, string> = {
    original: "Cópia original — como o mouse estava quando o app o viu pela primeira vez",
    manual: "Backup manual",
    exportado: "Exportado para arquivo",
    "antes-de-restaurar": "Automático, antes de restaurar",
    "antes-de-resetar-perfil": "Automático, antes de resetar um perfil",
    "antes-do-reset-de-fabrica": "Automático, antes do reset de fábrica",
  };
  function rotuloBackup(n: string): string {
    const tag = n.replace(/-?\d{8}-\d{6}$/, "");
    return ETIQUETAS[tag] ?? (tag.replace(/-/g, " ") || "Backup");
  }

  // ---------------------------------------------------------------- fábrica
  let fabrica = $state(false);
  let entendi = $state(false);
  async function fazerFabrica() {
    fabrica = false;
    entendi = false;
    const r = await acao<{ backup: string }>("reset_fabrica", {}, "Mouse e receptor voltaram ao de fábrica");
    if (r) avisar("info", "Backup feito antes do reset", r.backup, 8000);
    carregarBackups();
  }
</script>

<div class="perfis">
  <section>
    <h2 class="titulo">Perfis</h2>
    <p class="dim small intro">
      O mouse guarda 3 perfis. O ativo é o que está valendo agora; o que você edita nas outras abas é o marcado com "editando".
    </p>
    <ol class="lista">
      {#each app.perfis as p, i}
        <li class:ativo={app.ativo === i}>
          <span class="n num">{i + 1}</span>
          <div class="info">
            {#if editandoNome === i}
              <!-- svelte-ignore a11y_autofocus -->
              <input type="text" maxlength="24" bind:value={nomeTmp} autofocus placeholder="Perfil {i + 1}"
                onkeydown={(e) => (e.key === "Enter" ? salvarNome() : e.key === "Escape" && (editandoNome = null))}
                onblur={salvarNome} />
            {:else}
              <button class="nome" title="Mudar o nome" onclick={() => comecarNome(i)}>{nomePerfil(i)}<span class="lapis" aria-hidden="true">✎</span></button>
            {/if}
            <span class="small dim num">{resumo(p)}</span>
          </div>
          <div class="estado">
            {#if app.ativo === i}<span class="tag marca">ativo</span>{/if}
            {#if app.editando === i}<span class="tag">editando</span>{/if}
          </div>
          <div class="acoes">
            {#if app.ativo !== i}
              <button class="btn small" disabled={app.ocupado || app.mouse !== "pronto"} onclick={() => ativarPerfil(i).then(() => (app.editando = i))}>Usar</button>
            {/if}
            {#if app.editando !== i}
              <button class="btn small ghost" onclick={() => (app.editando = i)}>Editar</button>
            {/if}
            <details class="mais">
              <summary class="btn small ghost" aria-label="Mais opções do perfil {i + 1}">···</summary>
              <div class="menu">
                {#each app.perfis as _, j}
                  {#if j !== i}<button onclick={(e) => ((copiar = { de: i, para: j }), (e.currentTarget as HTMLElement).closest("details")?.removeAttribute("open"))}>Copiar para o perfil {j + 1}</button>{/if}
                {/each}
                <button class="perigo" onclick={(e) => ((resetar = i), (e.currentTarget as HTMLElement).closest("details")?.removeAttribute("open"))}>Voltar ao de fábrica…</button>
              </div>
            </details>
          </div>
        </li>
      {/each}
    </ol>
  </section>

  <section>
    <div class="cab">
      <h2 class="titulo">Backups</h2>
      <div class="row">
        <button class="btn" disabled={app.ocupado || app.mouse !== "pronto"} onclick={salvarBackup}>Salvar backup agora</button>
        <button class="btn ghost" disabled={app.ocupado || app.mouse !== "pronto"} onclick={exportar}>Exportar arquivo…</button>
        <button class="btn ghost" disabled={app.ocupado || app.mouse !== "pronto"} onclick={importar}>Abrir arquivo…</button>
      </div>
    </div>
    <p class="dim small intro">
      Um backup guarda os 3 perfis, as macros e a luz do receptor. O app salva um sozinho antes de restaurar ou resetar qualquer coisa.
    </p>
    {#if backups.length}
      <table class="backups">
        <tbody>
          {#each backups as b}
            <tr>
              <td class="quando num small">{quando(b.criado)}</td>
              <td>{rotuloBackup(b.nome)}{#if !b.valido}<span class="erro small"> · arquivo com defeito</span>{/if}</td>
              <td class="fw small faint num">{b.firmware ? `fw ${b.firmware}` : ""}</td>
              <td class="fim"><button class="btn small ghost" disabled={!b.valido || app.ocupado || app.mouse !== "pronto"} onclick={() => abrirBackup(b.caminho)}>Restaurar…</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if pasta}<button class="link small" onclick={() => call("abrir_pasta")}>abrir a pasta dos backups</button>{/if}
    {:else}
      <p class="faint small">Nenhum backup ainda.</p>
    {/if}
  </section>

  <section class="sobre">
    <h2 class="titulo">Aparelho</h2>
    <dl>
      <dt>Modelo</dt><dd>{app.info?.modelo ?? "—"}</dd>
      <dt>Conexão</dt><dd>{app.info ? NOMES_LIGACAO[app.info.ligacao] : "—"}</dd>
      <dt>Firmware do mouse</dt><dd class="num">{app.info?.fw_mouse ?? "—"}</dd>
      <dt>Firmware do receptor</dt><dd class="num">{app.info?.fw_receptor ?? "—"}</dd>
      <dt>Endereço</dt><dd class="num faint">{app.info?.caminho ?? "—"}</dd>
    </dl>
  </section>

  <section class="fabrica">
    <div>
      <h3>Voltar tudo ao de fábrica</h3>
      <p class="dim small">Apaga os 3 perfis, as macros e a luz, no mouse e no receptor. Um backup é salvo antes.</p>
    </div>
    <button class="btn danger" disabled={app.ocupado || app.mouse !== "pronto"} onclick={() => (fabrica = true)}>Reset de fábrica…</button>
  </section>
</div>

{#if copiar}
  <Modal title="Copiar perfil" onclose={() => (copiar = null)}>
    <p>Tudo do <strong>{nomePerfil(copiar.de)}</strong> (DPI, botões, desempenho) vai substituir o <strong>{nomePerfil(copiar.para)}</strong>.</p>
    {#snippet actions()}
      <button class="btn ghost" onclick={() => (copiar = null)}>Cancelar</button>
      <button class="btn primary" onclick={fazerCopia}>Copiar</button>
    {/snippet}
  </Modal>
{/if}

{#if resetar !== null}
  <Modal title="Voltar o perfil ao de fábrica" onclose={() => (resetar = null)}>
    <p>O <strong>{nomePerfil(resetar)}</strong> volta às configurações de fábrica. Um backup é salvo antes, caso queira voltar atrás.</p>
    {#snippet actions()}
      <button class="btn ghost" onclick={() => (resetar = null)}>Cancelar</button>
      <button class="btn danger" onclick={fazerReset}>Resetar perfil</button>
    {/snippet}
  </Modal>
{/if}

{#if restaurando}
  <Modal title="Restaurar backup" width={520} onclose={() => (restaurando = null)}>
    <p class="small dim">Salvo em {quando(restaurando.b.criado)}{restaurando.b.firmware ? ` · firmware ${restaurando.b.firmware}` : ""}</p>
    <fieldset class="escolha">
      <legend class="tag">o que restaurar</legend>
      {#each restaurando.b.perfis as bp, i}
        <label>
          <input type="checkbox" bind:checked={restaurando.perfis[i]} />
          <span><strong>{restaurando.b.nomes[i]?.trim() || `Perfil ${i + 1}`}</strong> <span class="small dim num">{resumo(bp)}</span></span>
        </label>
      {/each}
    </fieldset>
    <p class="small dim">
      {#if restaurando.perfis.every(Boolean)}
        Com todos os perfis marcados, também voltam as macros ({restaurando.b.macros.length}) e a luz do receptor.
      {:else}
        Só os perfis marcados são regravados; macros e luz ficam como estão.
      {/if}
      Antes, o app salva o estado atual.
    </p>
    {#snippet actions()}
      <button class="btn ghost" onclick={() => (restaurando = null)}>Cancelar</button>
      <button class="btn primary" disabled={!restaurando?.perfis.some(Boolean)} onclick={fazerRestauro}>Restaurar</button>
    {/snippet}
  </Modal>
{/if}

{#if fabrica}
  <Modal title="Reset de fábrica" onclose={() => ((fabrica = false), (entendi = false))}>
    <p>O mouse e o receptor voltam como saíram da caixa: perfis, botões, macros e luz. O receptor reinicia e o app reconecta sozinho.</p>
    <label class="entendi"><input type="checkbox" bind:checked={entendi} /> Entendi. O backup de agora fica salvo na lista.</label>
    {#snippet actions()}
      <button class="btn ghost" onclick={() => ((fabrica = false), (entendi = false))}>Cancelar</button>
      <button class="btn danger" disabled={!entendi} onclick={fazerFabrica}>Resetar tudo</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .perfis {
    max-width: 920px;
    display: flex;
    flex-direction: column;
    gap: 40px;
  }
  .titulo {
    font-size: 15px;
    font-weight: 600;
  }
  .intro {
    margin: 4px 0 14px;
    max-width: 560px;
  }
  .cab {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
  }
  .lista {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--rule);
  }
  .lista li {
    display: grid;
    grid-template-columns: 28px 1fr auto auto;
    align-items: center;
    gap: 14px;
    padding: 12px 6px;
    border-bottom: 1px solid var(--rule);
  }
  .lista li.ativo {
    background: var(--sheet);
  }
  .n {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: 1.5px solid var(--ink);
    font-weight: 600;
    font-size: 12px;
  }
  .ativo .n {
    background: var(--signal);
    color: var(--on-signal);
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .info input {
    height: 28px;
    max-width: 260px;
  }
  .nome {
    align-self: flex-start;
    border: 0;
    background: none;
    padding: 0;
    font: inherit;
    font-weight: 500;
    font-size: 14px;
    color: var(--ink);
  }
  .lapis {
    margin-left: 6px;
    color: var(--ink-3);
    opacity: 0;
    font-size: 12px;
  }
  .nome:hover .lapis {
    opacity: 1;
  }
  .estado {
    display: flex;
    gap: 6px;
  }
  .marca {
    background: var(--ink);
    color: var(--paper);
    padding: 1px 6px;
    border-radius: 3px;
  }
  .acoes {
    display: flex;
    gap: 6px;
    align-items: center;
    justify-content: flex-end;
    min-width: 170px;
  }
  .mais {
    position: relative;
  }
  .mais summary {
    list-style: none;
    letter-spacing: 1px;
  }
  .mais summary::-webkit-details-marker {
    display: none;
  }
  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 5;
    min-width: 200px;
    display: flex;
    flex-direction: column;
    padding: 4px;
    background: var(--sheet);
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.12);
  }
  .menu button {
    text-align: left;
    border: 0;
    background: none;
    padding: 7px 10px;
    border-radius: 3px;
    font-size: 13px;
    color: var(--ink);
  }
  .menu button:hover {
    background: var(--sheet-2);
  }
  .menu .perigo {
    color: var(--danger);
  }
  .backups {
    width: 100%;
    border-collapse: collapse;
    border-top: 1px solid var(--rule);
  }
  .backups td {
    padding: 8px 6px;
    border-bottom: 1px solid var(--rule);
    vertical-align: middle;
  }
  .quando {
    width: 170px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .fw {
    width: 110px;
  }
  .fim {
    width: 1%;
    text-align: right;
  }
  .link {
    margin-top: 10px;
    border: 0;
    background: none;
    padding: 0;
    color: var(--ink-2);
    text-decoration: underline;
  }
  .sobre dl {
    display: grid;
    grid-template-columns: 180px 1fr;
    gap: 6px 16px;
    margin: 12px 0 0;
    font-size: 13px;
  }
  .sobre dt {
    color: var(--ink-3);
  }
  .sobre dd {
    margin: 0;
  }
  .fabrica {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    padding: 16px 18px;
    border: 1px solid color-mix(in srgb, var(--danger) 40%, var(--rule));
    border-radius: var(--r);
  }
  .fabrica p {
    margin-top: 2px;
  }
  .escolha {
    border: 0;
    margin: 12px 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .escolha label,
  .entendi {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .entendi {
    margin-top: 14px;
  }
  .erro {
    color: var(--danger);
  }
</style>
