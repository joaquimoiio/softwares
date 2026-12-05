<script lang="ts">
  import { onDestroy } from "svelte";
  import { Circle, Square, Plus, MousePointer2, Trash2, ArrowUp, ArrowDown, Save, Link, ArrowBigDown, ArrowBigUp, Undo } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import KeyPicker from "../components/KeyPicker.svelte";
  import Modal from "../components/Modal.svelte";
  import { app, edit, saveNames } from "../lib/state.svelte";
  import { hidFromCode, hidLabel, MOUSE_NAMES } from "../lib/hid";
  import { keyName } from "../lib/util";
  import type { MacroAction } from "../lib/types";

  const v = $derived(app.views[app.editando]!);
  let cur = $state(0);
  let draft = $state<MacroAction[]>([]);
  let dirty = $state(false);
  let recording = $state(false);
  let fixedDelay = $state<number | null>(null);
  let picking = $state(false);
  let bindKey = $state<number | null>(null);
  let bindLayer = $state(0);
  let bindMode = $state(1);
  let repeatN = $state(3);

  $effect(() => {
    // troca de macro / recarga do teclado: pega o que está gravado
    const m = v.macros[cur];
    if (!dirty) draft = structuredClone($state.snapshot(m)) as MacroAction[];
  });

  function pick(i: number) {
    if (dirty && !confirm("Descartar as mudanças não salvas desta macro?")) return;
    stopRec();
    dirty = false;
    cur = i;
  }

  function change(f: () => void) {
    f();
    dirty = true;
  }

  // ------------------------------------------------ gravação
  let last = 0;
  const down = new Set<number>();
  function onKey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    const u = hidFromCode(e.code);
    if (u === null) return;
    const isDown = e.type === "keydown";
    if (isDown && down.has(u)) return;
    isDown ? down.add(u) : down.delete(u);
    const now = performance.now();
    if (draft.length) draft[draft.length - 1].espera = fixedDelay ?? Math.min(65000, Math.round(now - last));
    last = now;
    draft.push({ tipo: "tecla", codigo: u, aperta: isDown, espera: 0 });
    dirty = true;
  }
  function startRec() {
    draft = [];
    down.clear();
    recording = true;
    dirty = true;
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
  }
  function stopRec() {
    if (!recording) return;
    recording = false;
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
  }
  onDestroy(stopRec);

  function addKey(code: [number, number, number]) {
    const acts: MacroAction[] = [];
    const mods = [0, 1, 2, 3, 4, 5, 6, 7].filter((b) => code[1] & (1 << b)).map((b) => 224 + b);
    for (const m of mods) acts.push({ tipo: "tecla", codigo: m, aperta: true, espera: 10 });
    if (code[2]) {
      acts.push({ tipo: "tecla", codigo: code[2], aperta: true, espera: 30 });
      acts.push({ tipo: "tecla", codigo: code[2], aperta: false, espera: 10 });
    }
    for (const m of mods.reverse()) acts.push({ tipo: "tecla", codigo: m, aperta: false, espera: 10 });
    change(() => draft.push(...acts));
  }
  function addClick(btn: number) {
    change(() =>
      draft.push({ tipo: "mouse", codigo: btn, aperta: true, espera: 30 }, { tipo: "mouse", codigo: btn, aperta: false, espera: 10 })
    );
  }
  function move(i: number, d: number) {
    const j = i + d;
    if (j < 0 || j >= draft.length) return;
    change(() => ([draft[i], draft[j]] = [draft[j], draft[i]]));
  }

  async function save() {
    stopRec();
    if (await edit({ op: "macro_salvar", id: cur, acoes: $state.snapshot(draft) as MacroAction[] })) dirty = false;
  }
  function discard() {
    stopRec();
    dirty = false;
    draft = structuredClone($state.snapshot(v.macros[cur])) as MacroAction[];
  }

  const bound = (id: number) => v.avancadas.filter((b) => b.tipo === "macro" && b.id === id) as { camada: number; tecla: number; modo: number }[];
  const totalMs = $derived(draft.reduce((a, x) => a + x.espera, 0));
  const usedPct = $derived(Math.round((v.macros_uso.usado / v.macros_uso.total) * 100));
  const modeName = (m: number) => (m === 0 ? "enquanto segura" : m === 255 ? "liga/desliga" : m === 1 ? "uma vez" : `${m} vezes`);

  async function bind() {
    if (bindKey === null) return;
    const modo = bindMode === -1 ? Math.max(2, Math.min(254, repeatN)) : bindMode;
    if (await edit({ op: "macro_ligar", camada: bindLayer, tecla: bindKey, id: cur, modo })) bindKey = null;
  }
</script>

<div class="mc">
  <div class="card list">
    <div class="card-title"><h3>Macros</h3></div>
    {#each Array(16) as _, i}
      {@const n = v.macros[i]?.length ?? 0}
      <button class="mi" class:on={cur === i} onclick={() => pick(i)}>
        <span class="mn">M{i + 1}</span>
        <span class="grow mt" class:muted={!n}>{app.nomesMacro[i] || (n ? "Macro" : "vazia")}</span>
        <span class="tiny muted">{n ? `${n} ações` : ""}{bound(i).length ? ` · ${bound(i).map((b) => keyName(v, b.tecla)).join(", ")}` : ""}</span>
        {#if cur === i && dirty}<span class="chip warn tiny">não salvo</span>{/if}
      </button>
    {/each}
    <div class="mem">
      <div class="tiny muted">Memória de macros: {v.macros_uso.usado} / {v.macros_uso.total} bytes</div>
      <div class="membar"><div style="width:{usedPct}%"></div></div>
    </div>
  </div>

  <div class="card editor">
    <div class="row head">
      <span class="mn big">M{cur + 1}</span>
      <input
        type="text"
        class="grow"
        placeholder="Nome (só no app)"
        value={app.nomesMacro[cur] ?? ""}
        onchange={(e) => {
          app.nomesMacro[cur] = (e.target as HTMLInputElement).value;
          saveNames();
        }}
      />
      {#if dirty}
        <button class="btn ghost" onclick={discard}><Undo size={15} /> Descartar</button>
      {/if}
      <button class="btn primary" disabled={!dirty || app.ocupado} onclick={save}><Save size={15} /> Salvar no teclado</button>
    </div>

    <div class="row tools">
      {#if recording}
        <button class="btn danger" onclick={stopRec}><Square size={14} /> Parar gravação</button>
        <span class="rec"><span class="dot"></span> Gravando — digite a sequência no teclado</span>
      {:else}
        <button class="btn" onclick={startRec}><Circle size={14} color="#ff6b6b" fill="#ff6b6b" /> Gravar</button>
      {/if}
      <label class="small dim fx">
        <input type="checkbox" checked={fixedDelay !== null} onchange={(e) => (fixedDelay = (e.target as HTMLInputElement).checked ? 20 : null)} />
        espera fixa
        {#if fixedDelay !== null}<input type="number" min="0" max="5000" bind:value={fixedDelay} /> ms{/if}
      </label>
      <span class="grow"></span>
      <button class="btn sm" onclick={() => (picking = true)}><Plus size={14} /> Tecla</button>
      <button class="btn sm" onclick={() => addClick(1)}><MousePointer2 size={14} /> Clique</button>
      <button class="btn sm ghost" disabled={!draft.length} onclick={() => change(() => (draft = []))}><Trash2 size={14} /> Limpar</button>
    </div>

    <div class="timeline">
      {#each draft as a, i}
        <div class="act" class:up={!a.aperta}>
          <span class="idx tiny muted">{i + 1}</span>
          <span class="dir" title={a.aperta ? "aperta" : "solta"}>{#if a.aperta}<ArrowBigDown size={16} />{:else}<ArrowBigUp size={16} />{/if}</span>
          <span class="kname">{a.tipo === "mouse" ? MOUSE_NAMES[a.codigo] ?? `botão ${a.codigo}` : hidLabel(a.codigo)}</span>
          <span class="tiny muted">{a.aperta ? "aperta" : "solta"}</span>
          <span class="grow"></span>
          <span class="tiny muted">espera</span>
          <input type="number" min="0" max="65000" value={a.espera} onchange={(e) => change(() => (draft[i].espera = Math.max(0, Math.min(65000, +(e.target as HTMLInputElement).value))))} />
          <span class="tiny muted">ms</span>
          <button class="btn sm ghost icon-only" onclick={() => move(i, -1)} aria-label="subir"><ArrowUp size={14} /></button>
          <button class="btn sm ghost icon-only" onclick={() => move(i, 1)} aria-label="descer"><ArrowDown size={14} /></button>
          <button class="btn sm ghost icon-only" onclick={() => change(() => draft.splice(i, 1))} aria-label="remover"><Trash2 size={14} /></button>
        </div>
      {:else}
        <div class="emptyl">
          <p class="muted">Macro vazia.</p>
          <p class="small muted">Clique em <b>Gravar</b> e digite a sequência, ou adicione teclas uma a uma.</p>
        </div>
      {/each}
    </div>
    {#if draft.length}
      <div class="tiny muted foot">{draft.length} ações · duração ≈ {totalMs} ms</div>
    {/if}
  </div>

  <aside class="card bindc">
    <div class="card-title"><span class="icon"><Link size={18} /></span><h3>Ligar M{cur + 1} a uma tecla</h3></div>
    <div class="seg full">
      {#each [0, 1, 2, 3] as l}<button class:on={bindLayer === l} onclick={() => (bindLayer = l)}>Camada {l}</button>{/each}
    </div>
    <div class="minikb">
      <Keyboard
        compact
        onkeyclick={(i) => (bindKey = i)}
        deco={(i) => ({
          fill: bindKey === i ? "#5b45c9" : v.teclas[i].mapa[bindLayer].cat === "macro" ? "#7a5a1f" : "#272d3b",
          label: v.teclas[i].nome,
          outline: bindKey === i ? "var(--accent-2)" : undefined,
        })}
      />
    </div>
    <div class="label">Como repetir</div>
    <div class="col g6">
      {#each [[1, "Uma vez por toque"], [-1, "Repetir N vezes"], [0, "Enquanto estiver segurando"], [255, "Liga / desliga (toque para parar)"]] as [m, n]}
        <button class="opt" class:on={bindMode === m} onclick={() => (bindMode = m as number)}>{n}</button>
      {/each}
      {#if bindMode === -1}
        <label class="row small">Vezes: <input type="number" min="2" max="254" bind:value={repeatN} /></label>
      {/if}
    </div>
    <button class="btn primary" disabled={bindKey === null || !v.macros[cur]?.length} onclick={bind}>
      {bindKey === null ? "Escolha a tecla acima" : `Ligar em ${keyName(v, bindKey)} (camada ${bindLayer})`}
    </button>
    {#if !v.macros[cur]?.length}<p class="tiny muted">Salve a macro no teclado antes de ligar.</p>{/if}
    {#if bound(cur).length}
      <div class="sep"></div>
      <div class="label">Já ligada em</div>
      {#each bound(cur) as b}
        <div class="row small">
          <span class="grow">{keyName(v, b.tecla)} · camada {b.camada} · {modeName(b.modo)}</span>
          <button class="btn sm ghost" onclick={() => edit({ op: "remover_avancada", camada: b.camada, tecla: b.tecla })}>Desligar</button>
        </div>
      {/each}
    {/if}
  </aside>
</div>

{#if picking}
  <Modal title="Adicionar tecla à macro" onclose={() => (picking = false)} width="820px">
    <KeyPicker onpick={(c) => { if (c[0] === 16) addKey(c); picking = false; }} exclude={["perigo", "luz", "teclado", "midia", "mouse"]} height="360px" />
  </Modal>
{/if}

<style>
  .mc {
    display: grid;
    grid-template-columns: 260px minmax(0, 1fr) 360px;
    gap: 20px;
    align-items: start;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 14px;
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 8px;
    border-radius: 10px;
    background: transparent;
    border: 1px solid transparent;
    cursor: pointer;
    text-align: left;
  }
  .mi:hover {
    background: var(--panel-2);
  }
  .mi.on {
    background: var(--accent-bg);
    border-color: rgba(139, 108, 255, 0.4);
  }
  .mn {
    width: 34px;
    height: 24px;
    border-radius: 8px;
    background: var(--panel-3);
    display: grid;
    place-items: center;
    font-weight: 750;
    font-size: 12px;
    flex-shrink: 0;
  }
  .mn.big {
    width: 46px;
    height: 36px;
    font-size: 14px;
    background: var(--accent);
    color: #fff;
  }
  .mt {
    font-weight: 600;
  }
  .mem {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .membar {
    height: 6px;
    border-radius: 3px;
    background: var(--line-2);
    overflow: hidden;
  }
  .membar div {
    height: 100%;
    background: var(--accent);
  }
  .editor {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 600px;
  }
  .tools {
    flex-wrap: wrap;
    gap: 8px;
  }
  .rec {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--danger);
    font-weight: 600;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--danger);
    animation: breath 1s infinite;
  }
  @keyframes breath {
    50% {
      opacity: 0.2;
    }
  }
  .fx {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .fx input[type="number"] {
    width: 70px;
    height: 28px;
  }
  .timeline {
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow: auto;
    max-height: 560px;
  }
  .act {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 9px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    border-left: 3px solid var(--accent);
  }
  .act.up {
    border-left-color: var(--ok);
  }
  .idx {
    width: 20px;
  }
  .dir {
    display: flex;
    color: var(--accent-2);
  }
  .act.up .dir {
    color: var(--ok);
  }
  .kname {
    font-weight: 700;
    min-width: 60px;
  }
  .act input[type="number"] {
    width: 78px;
    height: 28px;
    text-align: right;
  }
  .emptyl {
    padding: 60px 20px;
    text-align: center;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .foot {
    text-align: right;
  }
  .bindc {
    display: flex;
    flex-direction: column;
    gap: 12px;
    position: sticky;
    top: 0;
  }
  .bindc .card-title {
    margin-bottom: 0;
  }
  .g6 {
    gap: 6px;
  }
  .opt {
    text-align: left;
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    cursor: pointer;
  }
  .opt.on {
    border-color: var(--accent);
    background: var(--accent-bg);
  }
  .seg.full button {
    padding: 7px 4px;
  }
</style>
