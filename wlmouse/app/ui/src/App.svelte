<script lang="ts">
  import { onMount } from "svelte";
  import { app, iniciar, perfil, nomePerfil, ativarPerfil, desfazer, refazer, trocarTema, type Secao } from "./lib/state.svelte";
  import { fotoReceptor } from "./lib/fotos";
  import { NOMES_LIGACAO, fmtDpi } from "./lib/util";
  import MouseStage from "./components/MouseStage.svelte";
  import Bateria from "./components/Bateria.svelte";
  import Botoes from "./sections/Botoes.svelte";
  import Dpi from "./sections/Dpi.svelte";
  import Desempenho from "./sections/Desempenho.svelte";
  import Macros from "./sections/Macros.svelte";
  import ReceptorSec from "./sections/Receptor.svelte";
  import Perfis from "./sections/Perfis.svelte";
  import Teste from "./sections/Teste.svelte";

  const SECOES: { id: Secao; nome: string }[] = [
    { id: "botoes", nome: "Botões" },
    { id: "dpi", nome: "DPI" },
    { id: "desempenho", nome: "Desempenho" },
    { id: "macros", nome: "Macros" },
    { id: "receptor", nome: "Receptor" },
    { id: "perfis", nome: "Perfis e backup" },
    { id: "teste", nome: "Teste" },
  ];

  let fotoRx = $state<string | null>(null);
  onMount(() => {
    // ?secao=dpi&tema=escuro abre direto numa tela (usado para os prints de revisão)
    const q = new URLSearchParams(location.search);
    const s = q.get("secao") as Secao | null;
    if (s && SECOES.some((x) => x.id === s)) app.secao = s;
    if (q.get("tema") === "escuro" || q.get("tema") === "claro") app.tema = q.get("tema") as "claro" | "escuro";
    iniciar();
    fotoReceptor().then((u) => (fotoRx = u));
  });

  const p = $derived(perfil());
  const estagio = $derived(p ? p.estagios[p.dpi_ativo] : null);

  function tecla(e: KeyboardEvent) {
    const alvo = e.target as HTMLElement;
    if (app.capturando || alvo?.tagName === "INPUT" || alvo?.isContentEditable) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      e.shiftKey ? refazer() : desfazer();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
      e.preventDefault();
      refazer();
    }
  }
</script>

<svelte:window onkeydown={tecla} />

{#if !app.conectado}
  <main class="vazio">
    {#if fotoRx}<img src={fotoRx} alt="Receptor do Beast Max" />{/if}
    <h1>Conecte o receptor ou o cabo do Beast Max</h1>
    <p class="dim">
      O app procura o mouse sozinho. Se o receptor já está na porta USB e nada acontece, falta a regra do udev que dá acesso
      ao aparelho (veja o README).
    </p>
    {#if app.erro}<p class="erro small">{app.erro}</p>{/if}
  </main>
{:else}
  <div class="janela">
    <header class="topo">
      <div class="marca">
        <span class="modelo">{app.info?.modelo ?? "BEAST MAX"}</span>
        <span class="tag">{app.info ? NOMES_LIGACAO[app.info.ligacao] : ""}</span>
      </div>

      <div class="perfis" role="tablist" aria-label="Perfil">
        <span class="tag">Perfil</span>
        {#each app.perfis as _, i}
          <button
            role="tab"
            aria-selected={app.ativo === i}
            class:sel={app.ativo === i}
            disabled={app.mouse !== "pronto" || app.ocupado}
            title={nomePerfil(i)}
            onclick={() => ativarPerfil(i).then(() => (app.editando = i))}>{i + 1}</button
          >
        {/each}
      </div>

      <div class="direita">
        {#if app.mouse === "pronto" || app.bateria}
          <Bateria nivel={app.bateria?.nivel ?? null} carregando={app.bateria?.carregando} />
        {/if}
        <div class="historico">
          <button class="btn ghost icon" title="Desfazer (Ctrl+Z)" aria-label="Desfazer" disabled={!app.hist.desfazer.length || app.ocupado} onclick={desfazer}>
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M5.5 3.5L2.5 6.5l3 3" /><path d="M2.8 6.5H10a3.5 3.5 0 010 7H7" /></svg>
          </button>
          <button class="btn ghost icon" title="Refazer (Ctrl+Shift+Z)" aria-label="Refazer" disabled={!app.hist.refazer.length || app.ocupado} onclick={refazer}>
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M10.5 3.5l3 3-3 3" /><path d="M13.2 6.5H6a3.5 3.5 0 000 7h3" /></svg>
          </button>
        </div>
        <button class="btn ghost icon" title={app.tema === "claro" ? "Tema escuro" : "Tema claro"} aria-label="Trocar tema" onclick={trocarTema}>
          <svg width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5" /><path d="M8 2a6 6 0 000 12z" fill="currentColor" /></svg>
        </button>
      </div>
    </header>

    <aside class="palco">
      <div class="foto">
        <MouseStage
          eid={app.info?.eid ?? null}
          selecionado={app.secao === "botoes" ? app.botao : null}
          rotulos={p?.botoes.map((b) => b.nome) ?? []}
          onpick={(i) => {
            app.secao = "botoes";
            app.botao = i;
          }}
        />
        {#if app.mouse === "dormindo"}
          <div class="sono" role="status">
            <strong>O mouse está dormindo</strong>
            <span>Mexa ou clique nele para acordar. O app continua tentando sozinho.</span>
          </div>
        {:else if app.mouse === "lendo" || app.mouse === "procurando"}
          <div class="sono" role="status"><span>Lendo o mouse…</span></div>
        {/if}
      </div>

      <dl class="leitura">
        <button onclick={() => (app.secao = "dpi")}>
          <dt class="tag">DPI</dt>
          <dd>
            <span class="grande num">{estagio ? fmtDpi(estagio) : "—"}</span>
            {#if p && estagio}
              <span class="sub"><i class="cor" style:background={estagio.cor}></i>estágio {p.dpi_ativo + 1} de {p.estagios.length}</span>
            {/if}
          </dd>
        </button>
        <button onclick={() => (app.secao = "desempenho")}>
          <dt class="tag">Polling</dt>
          <dd><span class="grande num">{p ? p.polling : "—"}</span><span class="sub">Hz</span></dd>
        </button>
        <button onclick={() => (app.secao = "desempenho")}>
          <dt class="tag">LOD</dt>
          <dd><span class="grande num">{p ? String(p.lod).replace(".", ",") : "—"}</span><span class="sub">mm</span></dd>
        </button>
      </dl>
    </aside>

    <section class="painel">
      <nav class="abas" aria-label="Seções">
        {#each SECOES as s}
          <button class:sel={app.secao === s.id} aria-current={app.secao === s.id ? "page" : undefined} onclick={() => (app.secao = s.id)}>{s.nome}</button>
        {/each}
      </nav>
      <div class="conteudo" class:inerte={app.mouse !== "pronto" && app.secao !== "teste"}>
        {#if app.secao === "botoes"}<Botoes />
        {:else if app.secao === "dpi"}<Dpi />
        {:else if app.secao === "desempenho"}<Desempenho />
        {:else if app.secao === "macros"}<Macros />
        {:else if app.secao === "receptor"}<ReceptorSec />
        {:else if app.secao === "perfis"}<Perfis />
        {:else}<Teste />{/if}
      </div>
    </section>
  </div>
{/if}

<div class="avisos" aria-live="polite">
  {#each app.avisos as a (a.id)}
    <div class="aviso {a.tipo}">
      <strong>{a.texto}</strong>
      {#if a.detalhe}<span>{a.detalhe}</span>{/if}
    </div>
  {/each}
</div>

<style>
  .janela {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(360px, 34%) 1fr;
    grid-template-rows: 56px 1fr;
  }

  .topo {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 0 16px 0 24px;
    border-bottom: 1px solid var(--rule);
    background: var(--paper);
  }
  .marca {
    display: flex;
    align-items: baseline;
    gap: 12px;
    min-width: 0;
  }
  .modelo {
    font-family: var(--mono);
    font-weight: 600;
    font-size: 15px;
    letter-spacing: 0.06em;
  }
  .perfis {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }
  .perfis .tag {
    margin-right: 4px;
  }
  .perfis button {
    width: 30px;
    height: 30px;
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    background: var(--sheet);
    font-family: var(--mono);
    font-weight: 600;
    font-size: 13px;
  }
  .perfis button:hover:not(:disabled):not(.sel) {
    border-color: var(--ink-3);
  }
  .perfis button.sel {
    background: var(--signal);
    border-color: var(--ink);
    color: var(--on-signal);
  }
  .perfis button:disabled:not(.sel) {
    opacity: 0.5;
  }
  .direita {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .historico {
    display: flex;
    gap: 2px;
    padding-left: 12px;
    border-left: 1px solid var(--rule);
  }

  .palco {
    display: grid;
    grid-template-rows: 1fr auto;
    background: var(--stage);
    border-right: 1px solid var(--rule);
    min-height: 0;
  }
  .foto {
    position: relative;
    min-height: 0;
  }
  .sono {
    position: absolute;
    left: 24px;
    right: 24px;
    bottom: 16px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 14px;
    background: var(--sheet);
    border: 1px solid var(--rule-2);
    border-left: 3px solid var(--signal);
    border-radius: var(--r-s);
    font-size: 12.5px;
  }
  .sono strong {
    font-size: 13px;
  }
  .leitura {
    margin: 0;
    display: grid;
    grid-template-columns: 1.5fr 1fr 1fr;
    border-top: 1px solid var(--rule);
  }
  .leitura button {
    text-align: left;
    padding: 14px 18px 16px;
    border: 0;
    border-left: 1px solid var(--rule);
    background: transparent;
  }
  .leitura button:first-child {
    border-left: 0;
    padding-left: 24px;
  }
  .leitura button:hover {
    background: color-mix(in srgb, var(--sheet) 50%, transparent);
  }
  dd {
    margin: 4px 0 0;
    display: flex;
    flex-direction: column;
  }
  .grande {
    font-size: 26px;
    font-weight: 500;
    line-height: 1.1;
    letter-spacing: -0.02em;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-2);
    margin-top: 2px;
  }
  .cor {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    border: 1px solid color-mix(in srgb, var(--ink) 30%, transparent);
  }

  .painel {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .abas {
    display: flex;
    gap: 2px;
    padding: 0 20px;
    border-bottom: 1px solid var(--rule);
  }
  .abas button {
    position: relative;
    height: 44px;
    padding: 0 12px;
    border: 0;
    background: none;
    color: var(--ink-2);
    font-weight: 500;
  }
  .abas button:hover {
    color: var(--ink);
  }
  .abas button.sel {
    color: var(--ink);
  }
  .abas button.sel::after {
    content: "";
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: -1px;
    height: 3px;
    background: var(--ink);
  }
  .conteudo {
    flex: 1;
    overflow: auto;
    padding: 24px 28px 40px;
  }
  .conteudo.inerte {
    opacity: 0.55;
    pointer-events: none;
  }

  .vazio {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
    padding: 40px;
  }
  .vazio img {
    width: 220px;
    margin-bottom: 8px;
  }
  .vazio p {
    max-width: 460px;
  }
  .erro {
    color: var(--danger);
  }

  .avisos {
    position: fixed;
    right: 18px;
    bottom: 18px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 60;
    pointer-events: none;
  }
  .aviso {
    min-width: 260px;
    max-width: 380px;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 10px 14px;
    background: var(--ink);
    color: var(--paper);
    border-radius: var(--r-s);
    font-size: 12.5px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
  }
  .aviso span {
    opacity: 0.75;
  }
  .aviso.ok {
    border-left: 4px solid var(--signal);
  }
  .aviso.erro {
    background: var(--danger);
    color: #fff;
  }
</style>
