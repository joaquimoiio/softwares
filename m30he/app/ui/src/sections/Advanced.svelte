<script lang="ts">
  import { Layers3, Timer, ToggleRight, ArrowLeftRight, Swords, Repeat2, Trash2, Pencil, Plus, X } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import KeyPicker from "../components/KeyPicker.svelte";
  import Modal from "../components/Modal.svelte";
  import Slider from "../components/Slider.svelte";
  import { app, edit } from "../lib/state.svelte";
  import { LAYER_NAME, keyName } from "../lib/util";
  import type { Binding, Code, Dks } from "../lib/types";

  type Kind = "dks" | "mt" | "tgl" | "rs" | "socd" | "oks";
  const v = $derived(app.views[app.editando]!);

  const TYPES: { id: Kind; name: string; icon: any; keys: 1 | 2; desc: string; color: string }[] = [
    { id: "dks", name: "DKS", icon: Layers3, keys: 1, desc: "Até 4 ações numa tecla, conforme a profundidade: uma ao começar a apertar, outra no fundo, outra ao subir…", color: "#2a8f8a" },
    { id: "mt", name: "Mod-Tap", icon: Timer, keys: 1, desc: "Toque rápido faz uma coisa; segurar faz outra (ex.: toque = Esc, segurar = Ctrl).", color: "#3d6fd6" },
    { id: "tgl", name: "Toggle", icon: ToggleRight, keys: 1, desc: "Aperta uma vez e a tecla fica “segurada” até apertar de novo.", color: "#9a5bd6" },
    { id: "rs", name: "Rappy Snappy", icon: ArrowLeftRight, keys: 2, desc: "Duas teclas: vale a que está mais funda. Ótimo para A/D em jogos de tiro.", color: "#c9792a" },
    { id: "socd", name: "SOCD", icon: Swords, keys: 2, desc: "Duas teclas opostas: decide quem vence quando as duas estão apertadas.", color: "#c94a6b" },
    { id: "oks", name: "OKS", icon: Repeat2, keys: 2, desc: "Uma tecla aciona também o par, usando o Rapid Trigger da outra.", color: "#6aa13a" },
  ];
  const typeOf = (id: string) => TYPES.find((t) => t.id === id)!;

  let mode = $state<Kind | null>(null);
  let layer = $state(0);
  let keys = $state<number[]>([]);
  let picking = $state<null | ((c: Code) => void)>(null);

  // formulários
  const EMPTY: Code = [0, 0, 0];
  let dks = $state<Dks>(newDks());
  let mt = $state({ tocar: [16, 0, 41] as Code, segurar: [16, 1, 0] as Code, tempo_ms: 200 });
  let tglCode = $state<Code>([16, 0, 4]);
  let pair = $state({ acionamento: 1.5, rt_desce: 0.1, rt_sobe: 0.1, prioridade: 0 });

  function newDks(): Dks {
    return {
      pontos: [1.0, 3.0, 3.0, 1.0],
      acoes: [
        { code: [16, 0, 4], barras: [4, 0, 0, 0] },
        { code: EMPTY, barras: [0, 0, 0, 0] },
        { code: EMPTY, barras: [0, 0, 0, 0] },
        { code: EMPTY, barras: [0, 0, 0, 0] },
      ],
    };
  }

  function start(k: Kind) {
    mode = k;
    keys = [];
    if (k === "dks") dks = newDks();
  }

  function editBinding(b: Binding) {
    layer = b.camada;
    if (b.tipo === "dks") {
      mode = "dks";
      keys = [b.tecla];
      dks = structuredClone($state.snapshot(b.dks)) as Dks;
    } else if (b.tipo === "mt") {
      mode = "mt";
      keys = [b.tecla];
      mt = { ...b.mt };
    } else if (b.tipo === "tgl") {
      mode = "tgl";
      keys = [b.tecla];
      tglCode = b.code;
    } else if (b.tipo === "par") {
      mode = b.modo;
      keys = [b.a, b.b];
      const t = v.teclas[b.a].curso;
      pair = { acionamento: t.acionamento, rt_desce: t.rt_desce, rt_sobe: t.rt_sobe, prioridade: t.prioridade };
    }
  }

  function clickKey(i: number) {
    if (!mode) {
      const b = bindingAt(i);
      if (b) editBinding(b);
      return;
    }
    const need = typeOf(mode).keys;
    if (need === 1) keys = [i];
    else keys = keys.includes(i) ? keys.filter((k) => k !== i) : [...keys, i].slice(-2);
  }

  function bindingAt(i: number): Binding | undefined {
    return v.avancadas.find((b) => b.camada === layer && b.tipo !== "macro" && ("tecla" in b ? b.tecla === i : b.a === i || b.b === i));
  }

  function deco(i: number) {
    const k = v.teclas[i];
    const c = k.mapa[layer];
    const b = bindingAt(i);
    const t = b ? typeOf(b.tipo === "par" ? b.modo : b.tipo) : null;
    const picked = keys.indexOf(i);
    return {
      fill: picked >= 0 ? "#5b45c9" : t ? t.color : "#272d3b",
      label: k.nome,
      sub: picked >= 0 && mode && typeOf(mode).keys === 2 ? (picked === 0 ? "A" : "B") : t ? t.name : c.cat === "macro" ? c.rotulo : undefined,
      outline: picked >= 0 ? "var(--accent-2)" : undefined,
      dim: !!mode && picked < 0 && !!b,
    };
  }

  const counts = $derived({
    dks: v.avancadas.filter((b) => b.tipo === "dks").length,
    mt: v.avancadas.filter((b) => b.tipo === "mt").length + 2 * v.avancadas.filter((b) => b.tipo === "par").length,
    tgl: v.avancadas.filter((b) => b.tipo === "tgl").length,
  });

  const label = (c: Code) => {
    if (!c[0] && !c[1] && !c[2]) return "— nada —";
    const it = app.catalogo?.keycodes.find((x) => x.code.join() === c.join());
    if (it) return it.label;
    if (c[0] === 16) {
      const m = ["Ctrl", "Shift", "Alt", "Win", "RCtrl", "RShift", "AltGr", "RWin"].filter((_, b) => c[1] & (1 << b));
      const base = app.catalogo?.keycodes.find((x) => x.code[0] === 16 && x.code[1] === 0 && x.code[2] === c[2]);
      return [...m, base?.label ?? ""].filter(Boolean).join("+");
    }
    return c.join(",");
  };

  // DKS: células ↔ barras
  const COLS = ["Começa a descer", "Chega ao fundo", "Sai do fundo", "Solta"];
  function cells(b: number[]): boolean[] {
    const c = [false, false, false, false];
    b.forEach((len, s) => {
      for (let j = s; j < s + len && j < 4; j++) c[j] = true;
    });
    return c;
  }
  function toBars(c: boolean[]): [number, number, number, number] {
    const b: [number, number, number, number] = [0, 0, 0, 0];
    let i = 0;
    while (i < 4) {
      if (c[i]) {
        let j = i;
        while (j < 4 && c[j]) j++;
        b[i] = j - i;
        i = j;
      } else i++;
    }
    return b;
  }
  function toggleCell(a: number, col: number) {
    const c = cells(dks.acoes[a].barras);
    c[col] = !c[col];
    dks.acoes[a].barras = toBars(c);
  }

  async function save() {
    if (!mode) return;
    const need = typeOf(mode).keys;
    if (keys.length !== need) return;
    let ok = false;
    if (mode === "dks") ok = await edit({ op: "dks", camada: layer, tecla: keys[0], dks: $state.snapshot(dks) as Dks });
    else if (mode === "mt") ok = await edit({ op: "mt", camada: layer, tecla: keys[0], mt: $state.snapshot(mt) });
    else if (mode === "tgl") ok = await edit({ op: "tgl", camada: layer, tecla: keys[0], code: tglCode });
    else ok = await edit({ op: "par", modo: mode, camada: layer, a: keys[0], b: keys[1], ...pair });
    if (ok) {
      mode = null;
      keys = [];
    }
  }

  function bindingTitle(b: Binding) {
    if (b.tipo === "par") return `${typeOf(b.modo).name}: ${keyName(v, b.a)} + ${keyName(v, b.b)}`;
    if (b.tipo === "macro") return `Macro M${b.id + 1} em ${keyName(v, b.tecla)}`;
    return `${typeOf(b.tipo).name} em ${keyName(v, b.tecla)}`;
  }
  function bindingDesc(b: Binding) {
    if (b.tipo === "mt") return `toque: ${label(b.mt.tocar)} · segurar: ${label(b.mt.segurar)} · ${b.mt.tempo_ms} ms`;
    if (b.tipo === "tgl") return `mantém: ${label(b.code)}`;
    if (b.tipo === "dks") return b.dks.acoes.filter((a) => a.code.some((x) => x)).map((a) => label(a.code)).join(" · ");
    if (b.tipo === "macro") return ["enquanto segura", "1×"][b.modo] ?? (b.modo === 255 ? "liga/desliga" : `${b.modo}×`);
    if (b.tipo === "par") return LAYER_NAME[b.camada];
    return "";
  }
  const PRIO = ["Última apertada vence", "A sempre vence", "B sempre vence", "Nenhuma (neutro)"];
</script>

<div class="adv">
  <div class="left">
    <div class="types">
      {#each TYPES as t}
        <button class="type" class:on={mode === t.id} onclick={() => start(t.id)} style="--tc:{t.color}">
          <div class="row"><span class="ti"><t.icon size={18} /></span><b class="grow">{t.name}</b><Plus size={15} /></div>
          <p class="tiny dim">{t.desc}</p>
        </button>
      {/each}
    </div>

    <div class="card">
      <div class="row">
        <div class="seg">
          {#each [0, 1, 2, 3] as l}
            <button class:on={layer === l} onclick={() => (layer = l)}>Camada {l}</button>
          {/each}
        </div>
        <span class="grow"></span>
        <span class="tiny muted">espaços usados: DKS {counts.dks}/32 · MT/pares {counts.mt}/32 · TGL {counts.tgl}/32</span>
      </div>
      <div class="kb">
        <Keyboard {deco} onkeyclick={clickKey} maxHeight="420px" compact />
      </div>
      <p class="tiny muted center">
        {#if mode}
          {typeOf(mode).keys === 2 ? "Clique em duas teclas (A e B)" : "Clique na tecla que vai receber"} o {typeOf(mode).name}.
        {:else}
          Clique numa tecla colorida para editar o que ela tem.
        {/if}
      </p>
    </div>

    <div class="card">
      <div class="card-title"><h3>Gravado neste perfil</h3><span class="tiny muted">{v.avancadas.length}</span></div>
      <div class="list">
        {#each v.avancadas as b}
          {@const t = b.tipo === "macro" ? null : typeOf(b.tipo === "par" ? b.modo : b.tipo)}
          <div class="item">
            <span class="sw" style="background:{t?.color ?? '#7a5a1f'}"></span>
            <div class="grow">
              <b>{bindingTitle(b)}</b>
              <div class="tiny muted">{bindingDesc(b)} · camada {b.camada}</div>
            </div>
            {#if b.tipo !== "macro"}
              <button class="btn sm ghost" onclick={() => editBinding(b)}><Pencil size={14} /> Editar</button>
            {/if}
            <button class="btn sm ghost" onclick={() => edit({ op: "remover_avancada", camada: b.camada, tecla: "tecla" in b ? b.tecla : b.a })}><Trash2 size={14} /> Remover</button>
          </div>
        {:else}
          <p class="small muted">Nenhuma tecla avançada ainda. Escolha um tipo acima para criar.</p>
        {/each}
      </div>
    </div>
  </div>

  <aside class="card insp">
    {#if !mode}
      <div class="idle">
        <Layers3 size={34} />
        <h3>Teclas avançadas</h3>
        <p class="small muted">Escolha um tipo à esquerda. Tudo fica gravado na memória do teclado e funciona em qualquer computador.</p>
      </div>
    {:else}
      {@const T = typeOf(mode)}
      <div class="col g14">
        <div class="row"><span class="ti big" style="--tc:{T.color}"><T.icon size={20} /></span><h2 class="grow">{T.name}</h2><button class="btn ghost sm icon-only" onclick={() => (mode = null)}><X size={16} /></button></div>
        <p class="small dim">{T.desc}</p>
        <div class="pick">
          {#if T.keys === 1}
            <span class="label">Tecla</span>
            <span class="chip" class:accent={keys.length}>{keys.length ? keyName(v, keys[0]) : "clique no teclado"}</span>
          {:else}
            <span class="label">Teclas</span>
            <span class="chip" class:accent={keys[0] !== undefined}>A: {keys[0] !== undefined ? keyName(v, keys[0]) : "?"}</span>
            <span class="chip" class:accent={keys[1] !== undefined}>B: {keys[1] !== undefined ? keyName(v, keys[1]) : "?"}</span>
          {/if}
          <span class="tiny muted">camada {layer}</span>
        </div>

        {#if mode === "mt"}
          <div class="field"><span class="label">Ao tocar</span><button class="btn codeb" onclick={() => (picking = (c) => (mt.tocar = c))}>{label(mt.tocar)}</button></div>
          <div class="field"><span class="label">Ao segurar</span><button class="btn codeb" onclick={() => (picking = (c) => (mt.segurar = c))}>{label(mt.segurar)}</button></div>
          <Slider label="Tempo para contar como “segurar”" value={mt.tempo_ms} min={10} max={1000} step={10} unit="ms" onchange={(x) => (mt.tempo_ms = x)} />
        {:else if mode === "tgl"}
          <div class="field"><span class="label">Função mantida</span><button class="btn codeb" onclick={() => (picking = (c) => (tglCode = c))}>{label(tglCode)}</button></div>
        {:else if mode === "dks"}
          <div class="label">Pontos (mm)</div>
          <div class="grid2">
            <Slider label="Aciona" value={dks.pontos[0]} min={0.1} max={3.7} step={0.1} decimals={1} onchange={(x) => (dks.pontos[0] = x)} />
            <Slider label="Fundo" value={dks.pontos[1]} min={0.1} max={3.7} step={0.1} decimals={1} onchange={(x) => (dks.pontos[1] = x)} />
            <Slider label="Sai do fundo" value={dks.pontos[2]} min={0.1} max={3.7} step={0.1} decimals={1} onchange={(x) => (dks.pontos[2] = x)} />
            <Slider label="Solta" value={dks.pontos[3]} min={0.1} max={3.7} step={0.1} decimals={1} onchange={(x) => (dks.pontos[3] = x)} />
          </div>
          <div class="label">Ações — marque quando cada uma fica apertada</div>
          <div class="dks">
            <div></div>
            {#each COLS as c}<div class="tiny muted colh">{c}</div>{/each}
            {#each dks.acoes as a, ai}
              <button class="btn sm codeb" onclick={() => (picking = (c) => (dks.acoes[ai].code = c))}>{label(a.code)}</button>
              {#each cells(a.barras) as on, ci}
                <button class="cell" class:on aria-label="ação {ai + 1} {COLS[ci]}" onclick={() => toggleCell(ai, ci)} disabled={!a.code.some((x) => x)}></button>
              {/each}
            {/each}
          </div>
          <p class="tiny muted">Uma célula sozinha = um toque naquele momento. Células seguidas = segura durante esse trecho.</p>
        {:else}
          <Slider label="Acionamento (as duas)" value={pair.acionamento} min={0.1} max={3.4} step={0.01} decimals={2} unit="mm" onchange={(x) => (pair.acionamento = x)} />
          <div class="grid2">
            <Slider label="RT ↓" value={pair.rt_desce} min={0.01} max={2.2} step={0.01} decimals={2} unit="mm" onchange={(x) => (pair.rt_desce = x)} />
            <Slider label="RT ↑" value={pair.rt_sobe} min={0.01} max={2.2} step={0.01} decimals={2} unit="mm" onchange={(x) => (pair.rt_sobe = x)} />
          </div>
          {#if mode === "socd"}
            <div class="label">Quando as duas estão apertadas</div>
            <div class="col g6">
              {#each PRIO as p, i}
                <button class="opt" class:on={pair.prioridade === i} onclick={() => (pair.prioridade = i)}>{p}</button>
              {/each}
            </div>
          {/if}
        {/if}

        <button class="btn primary" disabled={keys.length !== T.keys || app.ocupado} onclick={save}>Gravar {T.name}</button>
      </div>
    {/if}
  </aside>
</div>

{#if picking}
  <Modal title="Escolha a função" onclose={() => (picking = null)} width="820px">
    <KeyPicker onpick={(c) => { picking!(c); picking = null; }} exclude={["perigo"]} height="360px" />
  </Modal>
{/if}

<style>
  .adv {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 400px;
    gap: 20px;
    align-items: start;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .types {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  .type {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px;
    border-radius: 14px;
    background: var(--panel);
    border: 1px solid var(--line);
    cursor: pointer;
    text-align: left;
  }
  .type:hover {
    border-color: var(--tc);
  }
  .type.on {
    border-color: var(--tc);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--tc) 25%, transparent);
  }
  .ti {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--tc) 30%, transparent);
    color: #fff;
  }
  .ti.big {
    width: 38px;
    height: 38px;
  }
  .kb {
    margin-top: 12px;
  }
  .center {
    text-align: center;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .sw {
    width: 10px;
    height: 34px;
    border-radius: 4px;
  }
  .insp {
    position: sticky;
    top: 0;
  }
  .idle {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 40px 16px;
    color: var(--text-2);
  }
  .g14 {
    gap: 14px;
  }
  .g6 {
    gap: 6px;
  }
  .pick {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .codeb {
    justify-content: flex-start;
    font-weight: 650;
  }
  .dks {
    display: grid;
    grid-template-columns: 1.3fr repeat(4, 1fr);
    gap: 6px;
    align-items: center;
  }
  .colh {
    text-align: center;
    line-height: 1.2;
  }
  .cell {
    height: 30px;
    border-radius: 7px;
    border: 1px solid var(--line-2);
    background: var(--bg-2);
    cursor: pointer;
  }
  .cell.on {
    background: var(--accent);
    border-color: var(--accent-2);
  }
  .cell:disabled {
    opacity: 0.3;
    cursor: default;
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
</style>
