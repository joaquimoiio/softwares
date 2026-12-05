<script lang="ts">
  import { onMount } from "svelte";
  import { Gauge, LayoutDashboard, Keyboard, Sparkles, Lightbulb, ListVideo, Activity, Archive, Settings, Usb, Undo2, Redo2, History, Check, X, Info, RotateCcw } from "@lucide/svelte";
  import { app, init, undo, redo, saveNames, type Section } from "./lib/state.svelte";
  import { IS_TAURI } from "./lib/api";
  import Overview from "./sections/Overview.svelte";
  import Performance from "./sections/Performance.svelte";
  import Advanced from "./sections/Advanced.svelte";
  import Keymap from "./sections/Keymap.svelte";
  import Lighting from "./sections/Lighting.svelte";
  import Macros from "./sections/Macros.svelte";
  import Test from "./sections/Test.svelte";
  import Profiles from "./sections/Profiles.svelte";
  import SettingsSec from "./sections/Settings.svelte";

  const NAV: { id: Section; label: string; icon: any; desc: string }[] = [
    { id: "geral", label: "Visão geral", icon: LayoutDashboard, desc: "Tudo do perfil num relance" },
    { id: "desempenho", label: "Desempenho", icon: Gauge, desc: "Acionamento, Rapid Trigger e zonas mortas" },
    { id: "avancadas", label: "Teclas avançadas", icon: Sparkles, desc: "DKS, Mod-Tap, Toggle, RS, SOCD e OKS" },
    { id: "mapa", label: "Mapa de teclas", icon: Keyboard, desc: "O que cada tecla faz, em cada camada" },
    { id: "luz", label: "Iluminação", icon: Lightbulb, desc: "Efeitos, cores e pintura por tecla" },
    { id: "macros", label: "Macros", icon: ListVideo, desc: "Sequências gravadas e ligadas a teclas" },
    { id: "teste", label: "Teste & calibração", icon: Activity, desc: "Profundidade ao vivo de cada tecla" },
    { id: "perfis", label: "Perfis & backups", icon: Archive, desc: "Salvar, comparar, restaurar e guardião" },
    { id: "config", label: "Configurações", icon: Settings, desc: "Polling, travas, aparelho e reset" },
  ];
  const cur = $derived(NAV.find((n) => n.id === app.secao)!);
  let showHist = $state(false);
  let editingName: number | null = $state(null);

  onMount(() => {
    // permite abrir direto numa seção: index.html#desempenho&sel=9,14
    const h = new URLSearchParams(location.hash.slice(1).replace(/^([a-z]+)/, "secao=$1"));
    const s = h.get("secao") as Section | null;
    if (s && NAV.some((n) => n.id === s)) app.secao = s;
    if (h.get("sel")) app.sel = h.get("sel")!.split(",").map(Number);
    init();
  });

  function keys(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA")) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      e.shiftKey ? redo() : undo();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
      e.preventDefault();
      redo();
    }
  }

  function summary(p: number) {
    const v = app.views[p];
    if (!v) return "carregando…";
    if (!v.inicializado) return "vazio";
    const rt = v.teclas.filter((k) => k.curso.modo !== "normal").length;
    return `${v.luz.efeito_nome} · ${rt ? rt + " teclas RT" : "sem RT"}`;
  }
</script>

<svelte:window onkeydown={keys} />

<div class="shell">
  <aside class="side">
    <div class="brand">
      <div class="logo">M30</div>
      <div>
        <div class="title">M30 HE</div>
        <div class="tiny muted">configurador</div>
      </div>
    </div>

    <div class="device" class:on={app.conectado}>
      <div class="row">
        <span class="led"></span>
        <span class="grow">{app.conectado ? "Conectado" : app.carregando ? "Procurando…" : "Desconectado"}</span>
        <Usb size={15} />
      </div>
      {#if app.conectado && app.info}
        <div class="tiny muted">firmware {app.info.fw} · {app.caminho}</div>
      {:else if app.erro}
        <div class="tiny muted">{app.erro}</div>
      {/if}
    </div>

    <div class="label sideLabel">Perfil que você está editando</div>
    <div class="profiles">
      {#each [0, 1, 2] as p}
        <button class="prof" class:on={app.editando === p} onclick={() => (app.editando = p)} ondblclick={() => (editingName = p)}>
          <span class="pn">{p + 1}</span>
          <span class="pt">
            {#if editingName === p}
              <!-- svelte-ignore a11y_autofocus -->
              <input
                type="text"
                class="nameInput"
                autofocus
                value={app.nomes[p]}
                onclick={(e) => e.stopPropagation()}
                onblur={(e) => {
                  app.nomes[p] = (e.target as HTMLInputElement).value || `Perfil ${p + 1}`;
                  saveNames();
                  editingName = null;
                }}
                onkeydown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
              />
            {:else}
              <span class="pname">{app.nomes[p]}</span>
            {/if}
            <span class="tiny muted">{summary(p)}</span>
          </span>
          {#if app.ativo === p}
            <span class="chip ok tiny" title="Este é o perfil em uso no teclado agora">ativo</span>
          {:else}
            <span class="kbd" title="Para ativar no teclado: Fn+{'QWE'[p]}">Fn+{"QWE"[p]}</span>
          {/if}
        </button>
      {/each}
    </div>
    <div class="tiny muted sidehint">Dois cliques renomeiam. Para trocar o perfil em uso, aperte <span class="kbd">Fn</span>+<span class="kbd">Q</span>/<span class="kbd">W</span>/<span class="kbd">E</span> no teclado.</div>

    <nav>
      {#each NAV as n}
        <button class:on={app.secao === n.id} onclick={() => (app.secao = n.id)}>
          <n.icon size={18} />
          <span>{n.label}</span>
        </button>
      {/each}
    </nav>
    {#if !IS_TAURI}
      <div class="chip warn tiny simul">modo simulado (navegador)</div>
    {/if}
  </aside>

  <main>
    <header>
      <div>
        <h1>{cur.label}</h1>
        <div class="muted small">{cur.desc}</div>
      </div>
      <div class="grow"></div>
      <div class="editing">
        <span class="muted small">Editando</span>
        <span class="chip accent">Perfil {app.editando + 1}{app.nomes[app.editando] !== `Perfil ${app.editando + 1}` ? ` — ${app.nomes[app.editando]}` : ""}</span>
        {#if app.editando !== app.ativo}
          <span class="chip warn tiny" title="As mudanças são gravadas, mas só aparecem quando este perfil estiver ativo (Fn+{'QWE'[app.editando]})">não está ativo</span>
        {/if}
      </div>
    </header>
    <section class="content">
      {#if !app.views[app.editando]}
        <div class="empty">
          {#if app.conectado || app.carregando}
            <div class="spinner"></div>
            <p class="muted">Lendo a memória do teclado…</p>
          {:else}
            <Usb size={40} />
            <h2>Conecte o M30 HE</h2>
            <p class="muted">O app encontra o teclado sozinho assim que ele for conectado pelo cabo USB.</p>
          {/if}
        </div>
      {:else if app.views[app.editando] && !app.views[app.editando]!.inicializado && app.secao !== "perfis"}
        <div class="empty">
          <h2>Este perfil está vazio no teclado</h2>
          <p class="muted">Copie outro perfil para ele em “Perfis & backups”.</p>
          <button class="btn primary" onclick={() => (app.secao = "perfis")}>Ir para Perfis & backups</button>
        </div>
      {:else if app.secao === "geral"}<Overview />
      {:else if app.secao === "desempenho"}<Performance />
      {:else if app.secao === "avancadas"}<Advanced />
      {:else if app.secao === "mapa"}<Keymap />
      {:else if app.secao === "luz"}<Lighting />
      {:else if app.secao === "macros"}<Macros />
      {:else if app.secao === "teste"}<Test />
      {:else if app.secao === "perfis"}<Profiles />
      {:else if app.secao === "config"}<SettingsSec />
      {/if}
    </section>

    <footer>
      <div class="toasts">
        {#each app.toasts as t (t.id)}
          <div class="toast {t.kind}">
            <span class="ti">
              {#if t.kind === "ok"}<Check size={16} />{:else if t.kind === "erro"}<X size={16} />{:else if t.kind === "desfeito"}<RotateCcw size={16} />{:else}<Info size={16} />{/if}
            </span>
            <span class="grow">
              <span class="tt">{t.text}</span>
              {#if t.detail}<span class="td">{t.detail}</span>{/if}
            </span>
            {#if t.kind === "ok"}
              <button class="btn sm ghost" onclick={undo}>Desfazer</button>
            {/if}
          </div>
        {/each}
      </div>
      <div class="grow"></div>
      {#if app.ocupado}<span class="tiny muted">gravando…</span>{/if}
      <div class="undo">
        <button class="btn sm" onclick={undo} disabled={!app.hist.desfazer.length} title="Desfazer (Ctrl+Z)"><Undo2 size={15} /> Desfazer</button>
        <button class="btn sm icon-only" onclick={redo} disabled={!app.hist.refazer.length} title="Refazer (Ctrl+Shift+Z)"><Redo2 size={15} /></button>
        <button class="btn sm" class:primary={showHist} onclick={() => (showHist = !showHist)} title="Histórico de mudanças desta sessão">
          <History size={15} />
          {app.hist.desfazer.length}
        </button>
      </div>
      {#if showHist}
        <div class="hist">
          <div class="row"><h3 class="grow">Histórico desta sessão</h3><button class="btn ghost sm icon-only" onclick={() => (showHist = false)}><X size={15} /></button></div>
          <div class="tiny muted">Tudo é gravado na hora e conferido lendo de volta. Ctrl+Z desfaz do mais novo para o mais antigo.</div>
          <div class="hl">
            {#each app.hist.refazer.slice().reverse() as h}
              <div class="hi redo"><span class="grow">{h.rotulo}</span><span class="tiny muted">desfeito</span></div>
            {/each}
            {#each app.hist.desfazer as h, i}
              <div class="hi" class:top={i === 0}>
                <span class="grow">{h.rotulo}</span>
                <span class="tiny muted">{h.perfil !== null ? `P${h.perfil + 1} · ` : ""}{h.quando}</span>
              </div>
            {:else}
              {#if !app.hist.refazer.length}<div class="muted small">Nenhuma mudança ainda.</div>{/if}
            {/each}
          </div>
        </div>
      {/if}
    </footer>
  </main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 272px 1fr;
    height: 100vh;
  }
  .side {
    background: var(--bg-2);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    padding: 18px 14px;
    gap: 12px;
    overflow: auto;
  }
  .brand {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 0 6px 4px;
  }
  .logo {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    background: linear-gradient(135deg, var(--accent), var(--cyan));
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 13px;
    color: #fff;
  }
  .title {
    font-weight: 700;
    font-size: 16px;
  }
  .device {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 11px 12px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-weight: 600;
  }
  .led {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--danger);
    box-shadow: 0 0 8px var(--danger);
  }
  .device.on .led {
    background: var(--ok);
    box-shadow: 0 0 8px var(--ok);
  }
  .sideLabel {
    margin: 6px 6px -4px;
  }
  .profiles {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .prof {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px;
    border-radius: 12px;
    background: transparent;
    border: 1px solid transparent;
    cursor: pointer;
    text-align: left;
  }
  .prof:hover {
    background: var(--panel);
  }
  .prof.on {
    background: var(--panel);
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-bg);
  }
  .pn {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: var(--panel-3);
    display: grid;
    place-items: center;
    font-weight: 750;
  }
  .prof.on .pn {
    background: var(--accent);
    color: #fff;
  }
  .pt {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .pname {
    font-weight: 620;
  }
  .nameInput {
    height: 26px;
    padding: 0 6px;
    width: 120px;
  }
  .sidehint {
    padding: 0 6px;
    line-height: 1.6;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: 6px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    border: 0;
    background: transparent;
    color: var(--text-2);
    cursor: pointer;
    font-weight: 560;
    text-align: left;
  }
  nav button:hover {
    background: var(--panel);
    color: var(--text);
  }
  nav button.on {
    background: var(--accent-bg);
    color: #fff;
  }
  nav button.on :global(svg) {
    color: var(--accent-2);
  }
  .simul {
    align-self: flex-start;
    margin-top: auto;
  }
  main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 18px 28px 14px;
    border-bottom: 1px solid var(--line);
  }
  .editing {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .content {
    flex: 1;
    overflow: auto;
    padding: 22px 28px;
    min-height: 0;
  }
  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--text-2);
  }
  .spinner {
    width: 34px;
    height: 34px;
    border: 3px solid var(--line-2);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  footer {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 20px;
    border-top: 1px solid var(--line);
    background: var(--bg-2);
    min-height: 58px;
  }
  .toasts {
    display: flex;
    gap: 8px;
    align-items: center;
    min-width: 0;
    overflow: hidden;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px 6px 12px;
    border-radius: 10px;
    background: var(--panel);
    border: 1px solid var(--line-2);
    animation: fadein 0.15s;
    max-width: 640px;
  }
  .toast.ok {
    border-color: rgba(61, 220, 151, 0.4);
  }
  .toast.ok .ti {
    color: var(--ok);
  }
  .toast.erro {
    border-color: rgba(255, 107, 107, 0.45);
    background: #2a1619;
  }
  .toast.erro .ti {
    color: var(--danger);
  }
  .toast.desfeito .ti {
    color: var(--warn);
  }
  .toast.info .ti {
    color: var(--accent-2);
  }
  .ti {
    display: flex;
  }
  .tt {
    font-weight: 600;
    font-size: 13px;
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .td {
    display: block;
    font-size: 11.5px;
    color: var(--muted);
  }
  .undo {
    display: flex;
    gap: 6px;
  }
  .hist {
    position: absolute;
    right: 16px;
    bottom: 66px;
    width: 400px;
    max-height: 460px;
    background: var(--panel);
    border: 1px solid var(--line-2);
    border-radius: 14px;
    box-shadow: var(--shadow);
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 20;
    animation: fadein 0.12s;
  }
  .hl {
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .hi {
    display: flex;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--bg-2);
    font-size: 13px;
  }
  .hi.top {
    border: 1px solid var(--line-2);
  }
  .hi.redo {
    opacity: 0.5;
    text-decoration: line-through;
  }
</style>
