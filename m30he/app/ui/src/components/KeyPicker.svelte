<script lang="ts">
  import { Keyboard as KbIcon, Search } from "@lucide/svelte";
  import { app } from "../lib/state.svelte";
  import { codeFromEvent } from "../lib/hid";
  import type { CatalogItem, Code } from "../lib/types";

  interface Props {
    onpick: (code: Code, item?: CatalogItem) => void;
    /** mostra a aba "Macros" (M1–M16) */
    macros?: boolean;
    exclude?: string[];
    height?: string;
  }
  let { onpick, macros = false, exclude = [], height = "260px" }: Props = $props();

  const CATS: [string, string][] = [
    ["letras", "Letras e números"],
    ["navegacao", "Navegação"],
    ["simbolos", "Símbolos"],
    ["funcao", "F1–F24"],
    ["modificador", "Modificadores"],
    ["numerico", "Numérico"],
    ["midia", "Mídia"],
    ["mouse", "Mouse"],
    ["luz", "Luz do teclado"],
    ["teclado", "Teclado / Fn"],
    ["perigo", "Perigosas"],
  ];
  let cat = $state("letras");
  let q = $state("");
  let capturing = $state(false);
  let mods = $state(0);

  const items = $derived.by(() => {
    const all = (app.catalogo?.keycodes ?? []).filter((x) => !exclude.includes(x.cat));
    if (q.trim()) {
      const s = q.trim().toLowerCase();
      return all.filter((x) => x.label.toLowerCase().includes(s) || x.name.toLowerCase().includes(s));
    }
    return all.filter((x) => x.cat === cat);
  });

  function pick(it: CatalogItem) {
    let c = [...it.code] as Code;
    if (mods && c[0] === 16) c[1] |= mods;
    onpick(c, it);
    mods = 0;
  }

  function capture() {
    capturing = true;
    const h = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const c = codeFromEvent(e);
      // modificador sozinho: espera a próxima tecla, a não ser que solte
      if (c && c[2] === 0 && c[0] === 16) {
        const up = (ev: KeyboardEvent) => {
          if (ev.code === e.code) {
            window.removeEventListener("keyup", up, true);
            window.removeEventListener("keydown", h, true);
            capturing = false;
            onpick(c);
          }
        };
        window.addEventListener("keyup", up, true);
        return;
      }
      window.removeEventListener("keydown", h, true);
      capturing = false;
      if (c) onpick(c);
    };
    window.addEventListener("keydown", h, true);
  }

  const MODS: [number, string][] = [
    [1, "Ctrl"],
    [2, "Shift"],
    [4, "Alt"],
    [8, "Win"],
  ];
</script>

<div class="kp">
  <div class="row bar">
    <div class="search">
      <Search size={15} />
      <input type="search" placeholder="Buscar função (ex.: volume, F5, mouse)…" bind:value={q} />
    </div>
    <button class="btn" class:primary={capturing} onclick={capture}>
      <KbIcon size={16} />
      {capturing ? "Aperte a tecla agora…" : "Capturar tecla"}
    </button>
    <div class="seg" title="Somar modificadores à próxima tecla escolhida (combinação)">
      {#each MODS as [m, n]}
        <button class:on={mods & m} onclick={() => (mods ^= m)}>{n}+</button>
      {/each}
    </div>
  </div>
  <div class="body">
    {#if !q.trim()}
      <div class="cats">
        {#each CATS.filter(([c]) => !exclude.includes(c)) as [c, n]}
          <button class:on={cat === c} class:danger={c === "perigo"} onclick={() => (cat = c)}>{n}</button>
        {/each}
        {#if macros}
          <button class:on={cat === "macros"} onclick={() => (cat = "macros")}>Macros</button>
        {/if}
      </div>
    {/if}
    <div class="grid" style:max-height={height}>
      {#if cat === "macros" && !q.trim()}
        {#each Array(16) as _, i}
          <button class="item" onclick={() => onpick([112, i, 1])}>
            <span class="l">M{i + 1}</span>
            <span class="tiny muted">{app.nomesMacro[i] || "macro"}</span>
          </button>
        {/each}
      {:else}
        {#each items as it (it.code.join())}
          <button class="item" class:danger={it.danger} onclick={() => pick(it)} title={it.name}>
            <span class="l">{mods && it.code[0] === 16 && it.code[2] ? MODS.filter(([m]) => mods & m).map(([, n]) => n + "+").join("") : ""}{it.label}</span>
          </button>
        {:else}
          <div class="muted small">Nada encontrado.</div>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .kp {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .bar {
    flex-wrap: wrap;
  }
  .search {
    flex: 1;
    min-width: 220px;
    position: relative;
    display: flex;
    align-items: center;
    color: var(--muted);
  }
  .search :global(svg) {
    position: absolute;
    left: 11px;
  }
  .search input {
    width: 100%;
    padding-left: 34px;
  }
  .body {
    display: flex;
    gap: 14px;
  }
  .cats {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 170px;
    flex-shrink: 0;
  }
  .cats button {
    text-align: left;
    background: transparent;
    border: 0;
    padding: 7px 10px;
    border-radius: 7px;
    color: var(--text-2);
    cursor: pointer;
    font-weight: 550;
    font-size: 13px;
  }
  .cats button:hover {
    background: var(--panel-2);
    color: var(--text);
  }
  .cats button.on {
    background: var(--accent-bg);
    color: var(--accent-2);
  }
  .cats button.danger {
    color: var(--danger);
  }
  .grid {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
    gap: 6px;
    overflow: auto;
    align-content: start;
    padding-right: 4px;
  }
  .item {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    min-height: 48px;
    padding: 6px;
    border-radius: 9px;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-bottom-width: 3px;
    cursor: pointer;
    font-weight: 600;
    font-size: 13px;
    text-align: center;
  }
  .item:hover {
    border-color: var(--accent);
    background: var(--panel-3);
  }
  .item.danger {
    color: var(--danger);
    border-color: rgba(255, 107, 107, 0.35);
  }
  .l {
    line-height: 1.15;
  }
</style>
