<script lang="ts">
  import { app, perfil, editar, acao } from "../lib/state.svelte";
  import { usoDe, modDe, modsDoEvento, nomeCombinacao } from "../lib/teclas";
  import type { Funcao, Macro, TipoFuncao } from "../lib/types";

  const NOMES = ["Botão esquerdo", "Botão direito", "Clique da roda", "Lateral da frente", "Lateral de trás"];
  const PADRAO = [1, 2, 3, 5, 4];

  const p = $derived(perfil());
  const b = $derived(app.botao);
  const atual = $derived(p?.botoes[b] ?? null);

  type Aba = "mouse" | "dpi" | "tecla" | "midia" | "macro" | "outros";
  const ABAS: { id: Aba; nome: string }[] = [
    { id: "mouse", nome: "Mouse e rolagem" },
    { id: "dpi", nome: "DPI" },
    { id: "tecla", nome: "Tecla do teclado" },
    { id: "midia", nome: "Mídia e atalhos" },
    { id: "macro", nome: "Macro" },
    { id: "outros", nome: "Desativar" },
  ];
  const abaDoTipo = (t: TipoFuncao | undefined): Aba =>
    t === "dpi" ? "dpi" : t === "tecla" ? "tecla" : t === "midia" ? "midia" : t === "macro" ? "macro" : t === "desligado" ? "outros" : "mouse";

  let aba = $state<Aba>("mouse");
  let botaoVisto = -1;
  $effect(() => {
    // ao trocar de botão, abre a aba da função atual dele
    if (b !== botaoVisto && atual) {
      botaoVisto = b;
      aba = abaDoTipo(atual.tipo);
      dpiTrava = atual.tipo === "dpi" && atual.valor === 5 ? atual.dpi ?? 800 : 800;
      if (atual.tipo === "macro") {
        macroId = atual.valor;
        macroModo = atual.modo ?? 0x10;
        macroVezes = atual.vezes ?? 1;
      }
    }
  });

  const opcoes = $derived(app.catalogo?.funcoes ?? []);
  const doGrupo = (g: string) => opcoes.filter((o) => o.grupo === g).map((o) => o.funcao);

  function igual(f: Funcao, g: Funcao | null) {
    return !!g && f.tipo === g.tipo && f.valor === g.valor && (f.mods ?? 0) === (g.mods ?? 0);
  }

  function escolher(f: Funcao) {
    if (!p || igual(f, atual) && f.tipo !== "macro" && f.tipo !== "dpi") return;
    editar({ campo: "botao", botao: b, valor: { ...f } });
  }

  // ---- tecla
  let ouvindo = $state(false);
  $effect(() => {
    app.capturando = ouvindo;
    return () => (app.capturando = false);
  });
  let capt = $state<{ mods: number; uso: number } | null>(null);
  function tecla(e: KeyboardEvent) {
    if (!ouvindo) return;
    e.preventDefault();
    e.stopPropagation();
    const m = modDe(e.code);
    const uso = usoDe(e.code);
    if (m !== null) {
      capt = { mods: modsDoEvento(e) | m, uso: 0 };
      return;
    }
    if (uso === null) return;
    capt = { mods: modsDoEvento(e), uso };
    ouvindo = false;
  }
  function gravarTecla() {
    if (!capt) return;
    escolher({ tipo: "tecla", valor: capt.uso, mods: capt.mods, nome: "" });
    capt = null;
  }

  // ---- DPI travado
  let dpiTrava = $state(800);

  // ---- macro
  let macros = $state<Macro[] | null>(null);
  let macroId = $state(1);
  let macroModo = $state(0x10);
  let macroVezes = $state(1);
  $effect(() => {
    if (aba === "macro" && macros === null) {
      acao<Macro[]>("macros").then((m) => {
        macros = m ?? [];
        if (macros.length && !macros.some((x) => x.id === macroId)) macroId = macros[0].id;
      });
    }
  });
</script>

<svelte:window onkeydown={tecla} />

{#if p && atual}
  <div class="botoes">
    <ol class="lista" aria-label="Botões do mouse">
      {#each p.botoes as f, i}
        <li>
          <button class:sel={i === b} onclick={() => (app.botao = i)}>
            <span class="n num">{i + 1}</span>
            <span class="txt">
              <span class="fisico">{NOMES[i]}</span>
              <span class="funcao" class:mudou={!(f.tipo === "mouse" && f.valor === PADRAO[i])}>{f.nome}</span>
            </span>
          </button>
        </li>
      {/each}
    </ol>

    <section class="editor">
      <header>
        <span class="tag">botão {b + 1} · {NOMES[b]}</span>
        <h2>{atual.nome}</h2>
        {#if !(atual.tipo === "mouse" && atual.valor === PADRAO[b])}
          <button class="btn small ghost" onclick={() => escolher({ tipo: "mouse", valor: PADRAO[b], nome: "" })}>voltar ao padrão</button>
        {/if}
      </header>

      <nav class="abas" aria-label="Tipo de função">
        {#each ABAS as a}
          <button class:sel={aba === a.id} onclick={() => (aba = a.id)}>{a.nome}</button>
        {/each}
      </nav>

      <div class="opcoes">
        {#if aba === "mouse"}
          <div class="grade">
            {#each [...doGrupo("Mouse"), ...doGrupo("Rolagem")] as f}
              <button class="op" class:sel={igual(f, atual)} onclick={() => escolher(f)}>{f.nome}</button>
            {/each}
          </div>
        {:else if aba === "dpi"}
          <div class="grade">
            {#each doGrupo("DPI") as f}
              <button class="op" class:sel={igual(f, atual)} onclick={() => escolher(f)}>{f.nome}</button>
            {/each}
          </div>
          <div class="linha">
            <div>
              <h3>Travar DPI enquanto segura</h3>
              <p class="dim small">Útil para mira de precisão: o DPI cai para o valor escolhido só enquanto o botão está apertado.</p>
            </div>
            <div class="row">
              <input type="number" min="50" max={app.info?.dpi_max ?? 30000} step="50" bind:value={dpiTrava} style:width="100px" />
              <button class="btn" onclick={() => escolher({ tipo: "dpi", valor: 5, dpi: dpiTrava, nome: "" })}>usar</button>
            </div>
          </div>
        {:else if aba === "tecla"}
          <div class="captura" class:ouvindo>
            {#if ouvindo}
              <strong>Aperte a tecla ou combinação…</strong>
              <span class="dim small">{capt ? nomeCombinacao(capt.mods, capt.uso) : "Ctrl, Shift, Alt e Win podem ir junto."}</span>
              <button class="btn small ghost" onclick={() => ((ouvindo = false), (capt = null))}>cancelar</button>
            {:else if capt}
              <span class="tecla num">{nomeCombinacao(capt.mods, capt.uso)}</span>
              <div class="row">
                <button class="btn primary" onclick={gravarTecla}>Gravar no botão {b + 1}</button>
                <button class="btn ghost" onclick={() => (ouvindo = true)}>outra</button>
              </div>
            {:else}
              <button class="btn primary" onclick={() => ((ouvindo = true), (capt = null))}>Capturar tecla</button>
              <span class="dim small">
                {atual.tipo === "tecla" ? `Agora: ${atual.nome}` : "O botão vai funcionar como essa tecla (ou atalho) do teclado."}
              </span>
            {/if}
          </div>
        {:else if aba === "midia"}
          <div class="grade">
            {#each doGrupo("Mídia e atalhos") as f}
              <button class="op" class:sel={igual(f, atual)} onclick={() => escolher(f)}>{f.nome}</button>
            {/each}
          </div>
        {:else if aba === "macro"}
          {#if macros === null}
            <p class="dim">Lendo as macros…</p>
          {:else if macros.length === 0}
            <p class="dim">Nenhuma macro gravada no mouse. Crie uma na aba <button class="link" onclick={() => (app.secao = "macros")}>Macros</button>.</p>
          {:else}
            <div class="form">
              <label>
                <span class="tag">macro</span>
                <select bind:value={macroId}>
                  {#each macros as m}<option value={m.id}>{m.id} · {m.nome || "sem nome"}</option>{/each}
                </select>
              </label>
              <fieldset>
                <legend class="tag">como roda</legend>
                <label class="radio"><input type="radio" bind:group={macroModo} value={0x10} /> Uma vez a cada clique, repetindo
                  <input type="number" min="1" max="255" bind:value={macroVezes} style:width="64px" disabled={macroModo !== 0x10} /> vez(es)</label>
                <label class="radio"><input type="radio" bind:group={macroModo} value={0x11} /> Repete enquanto o botão estiver apertado</label>
                <label class="radio"><input type="radio" bind:group={macroModo} value={0x12} /> Liga no primeiro clique, desliga no segundo</label>
              </fieldset>
              <button class="btn primary" onclick={() => escolher({ tipo: "macro", valor: macroId, modo: macroModo, vezes: macroModo === 0x10 ? Math.max(1, Math.min(255, macroVezes)) : 0, nome: "" })}>
                Usar no botão {b + 1}
              </button>
            </div>
          {/if}
        {:else}
          <div class="linha">
            <div>
              <h3>Desativar o botão</h3>
              <p class="dim small">O botão deixa de fazer qualquer coisa. Bom para evitar cliques sem querer nas laterais.</p>
            </div>
            <button class="btn" class:primary={atual.tipo !== "desligado"} disabled={atual.tipo === "desligado"} onclick={() => escolher({ tipo: "desligado", valor: 0, nome: "" })}>
              {atual.tipo === "desligado" ? "Já desativado" : "Desativar"}
            </button>
          </div>
        {/if}
      </div>
    </section>
  </div>
{:else}
  <p class="dim">Lendo as configurações…</p>
{/if}

<style>
  .botoes {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 28px;
    max-width: 980px;
  }
  .lista {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--rule);
  }
  .lista button {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 11px 10px;
    border: 0;
    border-bottom: 1px solid var(--rule);
    background: transparent;
    text-align: left;
  }
  .lista button:hover {
    background: var(--sheet-2);
  }
  .lista button.sel {
    background: var(--sheet);
    box-shadow: inset 3px 0 var(--ink);
  }
  .n {
    flex: none;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: 1.5px solid var(--ink);
    font-size: 11.5px;
    font-weight: 600;
  }
  .sel .n {
    background: var(--signal);
    color: var(--on-signal);
  }
  .txt {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .fisico {
    font-size: 12px;
    color: var(--ink-3);
  }
  .funcao {
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .funcao.mudou::after {
    content: " ●";
    color: var(--warn);
    font-size: 9px;
    vertical-align: 2px;
  }

  .editor header {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: end;
    gap: 2px 12px;
    padding-bottom: 14px;
  }
  .editor header .tag {
    grid-column: 1 / -1;
  }
  .editor h2 {
    font-size: 22px;
    font-weight: 500;
    letter-spacing: -0.01em;
  }
  .abas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--rule);
  }
  .abas button {
    height: 28px;
    padding: 0 11px;
    border: 1px solid var(--rule-2);
    border-radius: 14px;
    background: transparent;
    font-size: 12.5px;
  }
  .abas button.sel {
    background: var(--ink);
    border-color: var(--ink);
    color: var(--paper);
  }
  .opcoes {
    padding-top: 16px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 6px;
  }
  .op {
    height: 38px;
    padding: 0 12px;
    text-align: left;
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    background: var(--sheet);
    font-size: 13px;
  }
  .op:hover {
    border-color: var(--ink-3);
  }
  .op.sel {
    background: var(--signal);
    border-color: var(--ink);
    color: var(--on-signal);
    font-weight: 600;
  }
  .linha {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    padding: 18px 0;
    margin-top: 10px;
    border-top: 1px solid var(--rule);
  }
  .linha:first-child {
    margin-top: 0;
    border-top: 0;
    padding-top: 0;
  }
  .linha p {
    max-width: 420px;
    margin-top: 2px;
  }
  .captura {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 22px;
    border: 1px dashed var(--rule-2);
    border-radius: var(--r);
  }
  .captura.ouvindo {
    border: 2px solid var(--signal);
    background: color-mix(in srgb, var(--signal) 10%, transparent);
  }
  .tecla {
    font-size: 24px;
    font-weight: 500;
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    align-items: flex-start;
  }
  .form label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  select {
    font: inherit;
    height: 32px;
    min-width: 240px;
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    background: var(--sheet);
    color: var(--ink);
    padding: 0 8px;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  legend {
    margin-bottom: 4px;
  }
  label.radio {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .link {
    border: 0;
    background: none;
    padding: 0;
    text-decoration: underline;
    color: var(--ink);
  }
</style>
