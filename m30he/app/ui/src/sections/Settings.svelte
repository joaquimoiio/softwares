<script lang="ts">
  import { Cpu, Lock, ShieldAlert, RefreshCw, TriangleAlert, Timer } from "@lucide/svelte";
  import Toggle from "../components/Toggle.svelte";
  import Modal from "../components/Modal.svelte";
  import { app, edit, toast } from "../lib/state.svelte";
  import { call } from "../lib/api";

  const v = $derived(app.views[app.editando]!);
  const D = $derived(v.desempenho);
  let resetOpen = $state(false);
  let typed = $state("");
  let resetting = $state(false);

  const dangers = $derived([0, 1, 2, 3].flatMap((l) => v.teclas.filter((k) => k.mapa[l].perigo).map((k) => ({ l, k }))));

  async function factoryReset() {
    resetting = true;
    try {
      const r: any = await call("reset_fabrica");
      toast("ok", "Teclado resetado para o padrão de fábrica", `backup salvo antes: ${r.backup}`, 9000);
      resetOpen = false;
    } catch (e) {
      toast("erro", "Reset falhou", String(e));
    } finally {
      resetting = false;
      typed = "";
    }
  }
</script>

<div class="st">
  <div class="col g16">
    <div class="card">
      <div class="card-title"><span class="icon"><Timer size={18} /></span><h2>Resposta</h2><span class="chip tiny">perfil {app.editando + 1}</span></div>
      <div class="opt">
        <div class="grow"><b>Taxa de polling</b><p class="small muted">Quantas vezes por segundo o teclado fala com o PC. 8000 Hz = menor atraso; use 1000 Hz se algum jogo ou USB se comportar mal.</p></div>
        <div class="seg">
          {#each [8000, 4000, 2000, 1000] as hz}
            <button class:on={D.polling_hz === hz} onclick={() => edit({ op: "desempenho", patch: { polling_hz: hz } })}>{hz}</button>
          {/each}
        </div>
      </div>
      <div class="sep"></div>
      <div class="opt">
        <div class="grow"><b>Tick rate</b><p class="small muted">Atraso entre eventos enviados (0 = sem limite).</p></div>
        <div class="seg">
          {#each [0, 30, 60] as t}
            <button class:on={D.tick_hz === t} onclick={() => edit({ op: "desempenho", patch: { tick_hz: t } })}>{t}</button>
          {/each}
        </div>
      </div>
      <div class="sep"></div>
      <div class="opt">
        <div class="grow"><b>Anti-bounce</b><p class="small muted">Filtro contra repetição dupla. Mais alto = mais seguro, um pouco mais lento.</p></div>
        <div class="seg">
          {#each [["baixo", "Baixo"], ["medio", "Médio"], ["alto", "Alto"]] as [k, n]}
            <button class:on={D.anti_bounce === k} onclick={() => edit({ op: "desempenho", patch: { anti_bounce: k } })}>{n}</button>
          {/each}
        </div>
      </div>
    </div>

    <div class="card">
      <div class="card-title"><span class="icon"><Lock size={18} /></span><h2>Travas para jogar</h2></div>
      <Toggle label="Bloquear tecla Windows" hint="Evita abrir o menu Iniciar no meio do jogo." value={D.trava_win} onchange={(x) => edit({ op: "desempenho", patch: { trava_win: x } })} />
      <Toggle label="Bloquear Alt+Tab" value={D.trava_alt_tab} onchange={(x) => edit({ op: "desempenho", patch: { trava_alt_tab: x } })} />
      <Toggle label="Bloquear Alt+F4" value={D.trava_alt_f4} onchange={(x) => edit({ op: "desempenho", patch: { trava_alt_f4: x } })} />
    </div>
  </div>

  <div class="col g16">
    <div class="card">
      <div class="card-title"><span class="icon"><Cpu size={18} /></span><h2>Aparelho</h2>
        <button class="btn sm" onclick={() => call("recarregar").then(() => toast("info", "Memória relida do teclado"))}><RefreshCw size={14} /> Reler do teclado</button>
      </div>
      <dl>
        <dt>Modelo</dt><dd>M30 HE (G-COME / Furycube) · USB 19f5:fb28</dd>
        <dt>Firmware</dt><dd>{app.info?.fw ?? "?"} · compilado em {app.info?.build ?? "?"}</dd>
        <dt>Dispositivo</dt><dd class="mono">{app.caminho ?? "—"}</dd>
        <dt>Tabela de teclas</dt><dd>{app.info && app.info.keycode_new === 0x35 ? "antiga (Fn tipo 240)" : "nova"}</dd>
        <dt>Perfil ativo</dt><dd>{app.ativo + 1} (troque com Fn+Q/W/E)</dd>
      </dl>
      <p class="tiny muted">Atualização de firmware não é feita por aqui: não existe arquivo oficial para este modelo e um erro pode inutilizar o teclado.</p>
    </div>

    {#if dangers.length}
      <div class="card">
        <div class="card-title"><span class="icon"><ShieldAlert size={18} /></span><h2>Atalhos perigosos</h2></div>
        {#each dangers as { l, k }}
          <div class="row dz">
            <span class="grow"><b>{l ? "Fn+" : ""}{k.nome}</b> <span class="muted small">(camada {l})</span> = <span class="dangert">{k.mapa[l].rotulo}</span></span>
            <button class="btn sm" onclick={() => edit({ op: "mapa", camada: l, teclas: [k.i], code: [16, 0, 0] })}>Desativar</button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="card danger">
      <div class="card-title"><span class="icon dz-i"><TriangleAlert size={18} /></span><h2>Zona de perigo</h2></div>
      <p class="small dim">O reset de fábrica apaga perfis, curso, mapa, macros e luz. Antes, o app salva um backup completo que você pode restaurar em “Perfis & backups”.</p>
      <button class="btn danger mt" onclick={() => (resetOpen = true)}>Resetar para o padrão de fábrica…</button>
    </div>
  </div>
</div>

{#if resetOpen}
  <Modal title="Resetar o teclado?" onclose={() => (resetOpen = false)}>
    <div class="col g12">
      <div class="alert danger"><TriangleAlert size={20} /><p>Isso apaga <b>todas</b> as configurações do teclado. Um backup é salvo antes.</p></div>
      <label class="small" for="rst">Digite <b>RESETAR</b> para confirmar:</label>
      <input id="rst" type="text" bind:value={typed} placeholder="RESETAR" />
    </div>
    {#snippet footer()}
      <button class="btn" onclick={() => (resetOpen = false)}>Cancelar</button>
      <button class="btn danger" disabled={typed.trim().toUpperCase() !== "RESETAR" || resetting} onclick={factoryReset}>{resetting ? "Resetando…" : "Resetar agora"}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .st {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
    align-items: start;
    max-width: 1400px;
  }
  .g16 {
    gap: 16px;
  }
  .g12 {
    gap: 12px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .opt p {
    margin-top: 3px;
  }
  dl {
    display: grid;
    grid-template-columns: 140px 1fr;
    gap: 10px 14px;
    margin: 0 0 14px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    user-select: text;
  }
  .dz {
    padding: 8px 0;
  }
  .dangert {
    color: var(--danger);
    font-weight: 650;
  }
  .card.danger {
    border-color: rgba(255, 107, 107, 0.3);
  }
  .dz-i {
    color: var(--danger) !important;
  }
  .mt {
    margin-top: 14px;
  }
</style>
