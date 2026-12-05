<script lang="ts">
  import { app, acao, avisar } from "../lib/state.svelte";
  import { usoDe, modDe, nomeTecla, NOMES_MODS } from "../lib/teclas";

  import type { EventoMacro as Ev, Macro } from "../lib/types";

  let lista = $state<Macro[] | null>(null);
  let sel = $state(1);
  let nome = $state("");
  let eventos = $state<Ev[]>([]);
  let sujo = $state(false);

  async function carregar() {
    lista = (await acao<Macro[]>("macros")) ?? [];
    abrir(sel);
  }
  $effect(() => {
    if (lista === null && app.mouse === "pronto") carregar();
  });

  function abrir(id: number) {
    sel = id;
    const m = lista?.find((x) => x.id === id);
    nome = m?.nome ?? "";
    eventos = m ? m.eventos.map((e) => ({ ...e })) : [];
    sujo = false;
    gravando = false;
  }

  // ---- gravação
  type ModoTempo = "real" | "fixo" | "sem";
  let gravando = $state(false);
  let modoTempo = $state<ModoTempo>("real");
  let fixo = $state(50);
  let t0 = 0;
  let mascara = 0;

  function iniciar() {
    eventos = [];
    mascara = 0;
    t0 = performance.now();
    gravando = true;
    sujo = true;
    app.capturando = true;
  }
  function parar() {
    gravando = false;
    app.capturando = false;
    // tira uma espera solta no fim
    while (eventos.length && eventos[eventos.length - 1].tipo === "espera") eventos.pop();
  }

  function push(e: Ev) {
    const agora = performance.now();
    if (eventos.length) {
      const ms = modoTempo === "real" ? Math.round(agora - t0) : modoTempo === "fixo" ? fixo : 0;
      if (ms > 0) eventos.push({ tipo: "espera", ms });
    }
    t0 = agora;
    eventos.push(e);
  }

  function tecla(e: KeyboardEvent, desce: boolean) {
    if (!gravando) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    const m = modDe(e.code);
    if (m !== null) return push({ tipo: "modificador", bit: m, desce });
    const u = usoDe(e.code);
    if (u !== null) push({ tipo: "tecla", uso: u, desce });
  }
  const BIT_MOUSE = [1, 4, 2, 8, 16]; // MouseEvent.button → máscara (esq, meio, dir, voltar, avançar)
  function mouse(e: MouseEvent, desce: boolean) {
    if (!gravando) return;
    e.preventDefault();
    const bit = BIT_MOUSE[e.button] ?? 0;
    if (!bit) return;
    mascara = desce ? mascara | bit : mascara & ~bit;
    push({ tipo: "botoes", mascara });
  }
  function roda(e: WheelEvent) {
    if (!gravando) return;
    e.preventDefault();
    push({ tipo: "roda", cima: e.deltaY < 0 });
  }

  // ---- edição
  const NOMES_BOTAO: [number, string][] = [[1, "esquerdo"], [2, "direito"], [4, "meio"], [8, "voltar"], [16, "avançar"]];
  function rotulo(e: Ev, i: number): { seta: string; texto: string } {
    switch (e.tipo) {
      case "tecla":
        return { seta: e.desce ? "↓" : "↑", texto: nomeTecla(e.uso) };
      case "modificador":
        return { seta: e.desce ? "↓" : "↑", texto: NOMES_MODS.find(([b]) => b === e.bit)?.[1] ?? "mod" };
      case "botoes": {
        const ant = (eventos.slice(0, i).reverse().find((x) => x.tipo === "botoes") as { mascara: number } | undefined)?.mascara ?? 0;
        const mud = ant ^ e.mascara;
        const n = NOMES_BOTAO.filter(([b]) => mud & b).map(([, n]) => n).join(" + ") || "botões";
        return { seta: e.mascara & mud ? "↓" : "↑", texto: `clique ${n}` };
      }
      case "roda":
        return { seta: e.cima ? "⤒" : "⤓", texto: e.cima ? "roda para cima" : "roda para baixo" };
      case "espera":
        return { seta: "", texto: "" };
    }
  }

  function tirar(i: number) {
    eventos.splice(i, 1);
    sujo = true;
  }
  function mudarEspera(i: number, v: string) {
    const ms = Math.max(0, Math.min(60000, Math.round(Number(v))));
    if (Number.isFinite(ms)) {
      (eventos[i] as { ms: number }).ms = ms;
      sujo = true;
    }
  }
  function ajustarTodas() {
    for (const e of eventos) if (e.tipo === "espera") e.ms = fixo;
    sujo = true;
  }

  const total = $derived(eventos.reduce((s, e) => s + (e.tipo === "espera" ? e.ms : 0), 0));
  const desbalanceado = $derived.by(() => {
    const abertas = new Set<string>();
    for (const e of eventos) {
      if (e.tipo === "tecla" || e.tipo === "modificador") {
        const k = e.tipo + (e.tipo === "tecla" ? e.uso : e.bit);
        e.desce ? abertas.add(k) : abertas.delete(k);
      }
    }
    return abertas.size > 0;
  });

  async function salvar() {
    if (!eventos.some((e) => e.tipo !== "espera")) return avisar("erro", "A macro está vazia");
    const r = await acao<Macro[]>("gravar_macro", { dados: { id: sel, nome: nome.trim() || `Macro ${sel}`, eventos } }, `Macro ${sel} gravada e conferida`);
    if (r) {
      lista = r;
      abrir(sel);
    }
  }
  async function apagar() {
    if (!confirm(`Apagar a macro ${sel}? Botões que usam ela voltam à função de fábrica.`)) return;
    const r = await acao<Macro[]>("apagar_macro", { id: sel }, `Macro ${sel} apagada`);
    if (r) {
      lista = r;
      abrir(sel);
    }
  }
</script>

<svelte:window onkeydown={(e) => tecla(e, true)} onkeyup={(e) => tecla(e, false)} />

<div class="macros">
  <ol class="slots" aria-label="Espaços de macro">
    {#each [1, 2, 3, 4] as id}
      {@const m = lista?.find((x) => x.id === id)}
      <li>
        <button class:sel={sel === id} onclick={() => abrir(id)}>
          <span class="tag">macro {id}</span>
          <span class:faint={!m}>{m ? m.nome || "sem nome" : "vazia"}</span>
          {#if m}<span class="small faint">{m.eventos.filter((e) => e.tipo !== "espera").length} ações</span>{/if}
        </button>
      </li>
    {/each}
    <li class="nota small dim">As macros são do mouse inteiro (valem nos 3 perfis). Para usar, escolha "Macro" na função de um botão.</li>
  </ol>

  <section class="editor">
    <div class="topo">
      <label class="nome">
        <span class="tag">nome</span>
        <input type="text" maxlength="40" placeholder="Macro {sel}" bind:value={nome} oninput={() => (sujo = true)} />
      </label>
      <div class="row">
        {#if lista?.some((x) => x.id === sel)}<button class="btn danger" onclick={apagar}>Apagar</button>{/if}
        <button class="btn primary" disabled={!sujo || gravando || app.ocupado} onclick={salvar}>Gravar no mouse</button>
      </div>
    </div>

    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="gravador" class:ativo={gravando} role="application" aria-label="Área de gravação"
      onmousedown={(e) => mouse(e, true)} onmouseup={(e) => mouse(e, false)} onwheel={roda} oncontextmenu={(e) => gravando && e.preventDefault()}>
      {#if gravando}
        <strong>Gravando — use o teclado, clique e role aqui dentro</strong>
        <button class="btn" onclick={(e) => { e.stopPropagation(); parar(); }} onmousedown={(e) => e.stopPropagation()} onmouseup={(e) => e.stopPropagation()}>Parar</button>
      {:else}
        <div class="row">
          <button class="btn primary" onclick={iniciar}>{eventos.length ? "Gravar de novo" : "Começar a gravar"}</button>
          <div class="tempos" role="radiogroup" aria-label="Tempo entre as ações">
            <label><input type="radio" bind:group={modoTempo} value="real" /> tempo real</label>
            <label><input type="radio" bind:group={modoTempo} value="fixo" /> fixo de <input type="number" min="1" max="60000" bind:value={fixo} style:width="70px" /> ms</label>
            <label><input type="radio" bind:group={modoTempo} value="sem" /> sem espera</label>
          </div>
        </div>
      {/if}
    </div>

    {#if eventos.length}
      <div class="resumo small dim">
        <span>{eventos.filter((e) => e.tipo !== "espera").length} ações · {(total / 1000).toLocaleString("pt-BR", { maximumFractionDigits: 2 })} s no total</span>
        {#if modoTempo === "fixo" && !gravando}<button class="btn small ghost" onclick={ajustarTodas}>pôr todas as esperas em {fixo} ms</button>{/if}
      </div>
      {#if desbalanceado}<p class="aviso small">Tem tecla apertada que não é solta no fim. O mouse vai deixar ela "presa" até você apertar de novo.</p>{/if}
      <ol class="eventos">
        {#each eventos as e, i}
          {#if e.tipo === "espera"}
            <li class="espera">
              <span class="faint">espera</span>
              <input type="number" min="0" max="60000" value={e.ms} onchange={(ev) => mudarEspera(i, (ev.target as HTMLInputElement).value)} />
              <span class="faint">ms</span>
              <button class="x" aria-label="Tirar espera" onclick={() => tirar(i)}>×</button>
            </li>
          {:else}
            {@const r = rotulo(e, i)}
            <li>
              <span class="seta">{r.seta}</span>
              <span class="ev">{r.texto}</span>
              <button class="x" aria-label="Tirar ação" onclick={() => tirar(i)}>×</button>
            </li>
          {/if}
        {/each}
      </ol>
    {:else if !gravando}
      <p class="dim small vazio">Nada gravado. Clique em "Começar a gravar" e digite ou clique o que a macro deve repetir.</p>
    {/if}
  </section>
</div>

<style>
  .macros {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 28px;
    max-width: 980px;
  }
  .slots {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--rule);
  }
  .slots button {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    padding: 10px 12px;
    border: 0;
    border-bottom: 1px solid var(--rule);
    background: transparent;
    text-align: left;
  }
  .slots button:hover {
    background: var(--sheet-2);
  }
  .slots button.sel {
    background: var(--sheet);
    box-shadow: inset 3px 0 var(--ink);
  }
  .nota {
    padding: 12px 4px;
  }
  .topo {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
  }
  .nome {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
    max-width: 340px;
  }
  .gravador {
    margin-top: 16px;
    min-height: 92px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 18px 20px;
    border: 1px dashed var(--rule-2);
    border-radius: var(--r);
  }
  .gravador.ativo {
    border: 2px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 7%, transparent);
    cursor: crosshair;
  }
  .gravador.ativo strong::before {
    content: "";
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 8px;
    border-radius: 50%;
    background: var(--danger);
    animation: pisca 1s steps(2) infinite;
  }
  @keyframes pisca {
    50% {
      opacity: 0;
    }
  }
  .tempos {
    display: flex;
    gap: 16px;
    margin-left: 12px;
    font-size: 12.5px;
  }
  .tempos label {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .tempos input[type="number"] {
    height: 26px;
  }
  .resumo {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 18px 0 8px;
  }
  .aviso {
    color: var(--warn);
    margin-bottom: 8px;
  }
  .eventos {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--rule);
  }
  .eventos li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 6px;
    border-bottom: 1px solid var(--rule);
    font-size: 13px;
  }
  .eventos li.espera {
    gap: 4px;
    padding: 1px 6px 1px 34px;
    font-family: var(--mono);
    font-size: 11px;
    background: var(--sheet-2);
  }
  .espera input {
    width: 58px;
    height: 20px;
    padding: 0 4px;
    border-color: transparent;
    background: transparent;
    font-size: 11px;
    text-align: right;
  }
  .espera input:hover,
  .espera input:focus {
    border-color: var(--rule-2);
    background: var(--sheet);
  }
  .espera .x {
    height: 18px;
    font-size: 14px;
  }
  .seta {
    width: 18px;
    text-align: center;
    font-weight: 600;
  }
  .ev {
    flex: 1;
  }
  .espera .faint:last-of-type {
    flex: 1;
  }
  .x {
    width: 22px;
    height: 22px;
    border: 0;
    background: none;
    color: var(--ink-3);
    font-size: 16px;
    border-radius: 3px;
  }
  .x:hover {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .vazio {
    margin-top: 18px;
  }
</style>
