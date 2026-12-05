<script lang="ts">
  import { RotateCcw, TriangleAlert, Layers } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import KeyPicker from "../components/KeyPicker.svelte";
  import SelectBar from "../components/SelectBar.svelte";
  import Modal from "../components/Modal.svelte";
  import { app, edit } from "../lib/state.svelte";
  import { isRemapped, names } from "../lib/util";
  import type { CatalogItem, Code } from "../lib/types";

  const v = $derived(app.views[app.editando]!);
  let layer = $state(0);
  let confirmDanger: { code: Code; item?: CatalogItem } | null = $state(null);

  const LAYERS = [
    { n: "Camada 0", d: "normal" },
    { n: "Camada 1", d: "segurando Fn" },
    { n: "Camada 2", d: "alternativa" },
    { n: "Camada 3", d: "Fn (alternativa)" },
  ];

  const ADV: Record<string, string> = { avancada: "#1f6f7a", macro: "#7a5a1f" };

  function deco(i: number) {
    const k = v.teclas[i];
    const c = k.mapa[layer];
    const changed = isRemapped(k, layer);
    return {
      fill: c.perigo ? "#5a2228" : ADV[c.cat] ?? (changed ? "#3b2f73" : "#272d3b"),
      label: c.rotulo,
      sub: layer > 0 || changed ? k.nome : undefined,
      dot: changed ? (c.perigo ? "var(--danger)" : "var(--accent-2)") : undefined,
      outline: c.perigo ? "var(--danger)" : undefined,
    };
  }

  const remapCount = $derived([0, 1, 2, 3].map((l) => v.teclas.filter((k) => isRemapped(k, l)).length));

  function apply(code: Code, item?: CatalogItem) {
    if (!app.sel.length) return;
    if (item?.danger) {
      confirmDanger = { code, item };
      return;
    }
    edit({ op: "mapa", camada: layer, teclas: app.sel, code });
  }
</script>

<div class="km">
  <div class="left">
    <div class="layers">
      {#each LAYERS as L, i}
        <button class:on={layer === i} onclick={() => (layer = i)}>
          <span class="ln">{L.n}</span>
          <span class="tiny muted">{L.d}</span>
          {#if remapCount[i]}<span class="chip accent tiny">{remapCount[i]} mudada{remapCount[i] > 1 ? "s" : ""}</span>{/if}
        </button>
      {/each}
    </div>

    <div class="card">
      <SelectBar />
      <div class="kb"><Keyboard {deco} maxHeight="440px" /></div>
      <div class="legend tiny muted">
        <span><i style="background:#3b2f73"></i> diferente da fábrica</span>
        <span><i style="background:#1f6f7a"></i> tecla avançada</span>
        <span><i style="background:#7a5a1f"></i> macro</span>
        <span><i style="background:#5a2228"></i> perigosa (reset/boot)</span>
      </div>
    </div>

    <div class="card">
      <div class="card-title">
        <h3>Nova função {app.sel.length ? `para ${names(v, app.sel)}` : ""} <span class="muted">— {LAYERS[layer].n}</span></h3>
      </div>
      {#if app.sel.length}
        <KeyPicker onpick={apply} exclude={[]} height="240px" />
      {:else}
        <p class="muted small">Selecione uma ou mais teclas no desenho acima e escolha aqui o que elas devem fazer. Grava na hora.</p>
      {/if}
    </div>
  </div>

  <aside class="card insp">
    <div class="card-title"><span class="icon"><Layers size={18} /></span><h3>{app.sel.length === 1 ? `Tecla ${v.teclas[app.sel[0]].nome}` : app.sel.length ? `${app.sel.length} teclas` : "Detalhes"}</h3></div>
    {#if app.sel.length === 1}
      {@const k = v.teclas[app.sel[0]]}
      <div class="col g8">
        {#each [0, 1, 2, 3] as l}
          <button class="lrow" class:on={l === layer} onclick={() => (layer = l)}>
            <span class="tiny muted lname">{LAYERS[l].n}</span>
            <span class="grow"><b class:danger={k.mapa[l].perigo}>{k.mapa[l].rotulo}</b></span>
            {#if isRemapped(k, l)}<span class="tiny muted">fábrica: {k.fabrica[l]?.rotulo}</span>{/if}
          </button>
        {/each}
      </div>
      <div class="sep"></div>
    {:else if !app.sel.length}
      <p class="small muted">
        Cada tecla tem 4 camadas. A camada 0 é o uso normal; a 1 vale enquanto você segura <span class="kbd">Fn</span>. As camadas 2 e 3 são usadas por funções como Fn2/Fn3.
      </p>
      <div class="sep"></div>
      <div class="small dim">Mudanças neste perfil: {remapCount.reduce((a, b) => a + b, 0)}</div>
    {/if}
    {#if app.sel.length}
      <div class="col g8">
        <button class="btn" onclick={() => edit({ op: "mapa_fabrica", camada: layer, teclas: app.sel })}><RotateCcw size={15} /> Voltar ao de fábrica nesta camada</button>
        <button class="btn ghost" onclick={() => edit({ op: "mapa_fabrica", camada: null, teclas: app.sel })}>Voltar ao de fábrica em todas as camadas</button>
        <button class="btn ghost" onclick={() => edit({ op: "mapa", camada: layer, teclas: app.sel, code: [16, 0, 0] })}>Desativar (não faz nada)</button>
      </div>
    {/if}
  </aside>
</div>

{#if confirmDanger}
  <Modal title="Função perigosa" onclose={() => (confirmDanger = null)}>
    <div class="alert danger">
      <TriangleAlert size={20} />
      <div>
        <p><b>{confirmDanger.item?.label}</b> {confirmDanger.code[1] === 8 ? "apaga TODAS as configurações do teclado quando apertada." : "coloca o teclado em modo de atualização de firmware."}</p>
        <p class="small">Tem certeza que quer colocar isso em {names(v, app.sel)} ({LAYERS[layer].n})?</p>
      </div>
    </div>
    {#snippet footer()}
      <button class="btn" onclick={() => (confirmDanger = null)}>Cancelar</button>
      <button class="btn danger" onclick={() => { edit({ op: "mapa", camada: layer, teclas: app.sel, code: confirmDanger!.code }); confirmDanger = null; }}>Colocar mesmo assim</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .km {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 20px;
    align-items: start;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .layers {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .layers button {
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: flex-start;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--panel);
    border: 1px solid var(--line);
    cursor: pointer;
    text-align: left;
  }
  .layers button.on {
    border-color: var(--accent);
    background: var(--accent-bg);
  }
  .ln {
    font-weight: 650;
  }
  .kb {
    margin-top: 12px;
  }
  .legend {
    display: flex;
    gap: 18px;
    justify-content: center;
    margin-top: 8px;
  }
  .legend i {
    display: inline-block;
    width: 10px;
    height: 10px;
    border-radius: 3px;
    margin-right: 5px;
    vertical-align: -1px;
  }
  .insp {
    position: sticky;
    top: 0;
  }
  .g8 {
    gap: 8px;
  }
  .lrow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    cursor: pointer;
    text-align: left;
  }
  .lrow.on {
    border-color: var(--accent);
  }
  .lname {
    width: 62px;
  }
  b.danger {
    color: var(--danger);
  }
</style>
