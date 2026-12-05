<script lang="ts">
  import { onMount } from "svelte";
  import { Paintbrush, PaintBucket, Pipette, Sun, Radio, Palette } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import Slider from "../components/Slider.svelte";
  import ColorPicker from "../components/ColorPicker.svelte";
  import SelectBar from "../components/SelectBar.svelte";
  import { app, edit, live, WASD, NUM_KEYS } from "../lib/state.svelte";
  import { tint, hslHex } from "../lib/util";

  const v = $derived(app.views[app.editando]!);
  const L = $derived(v.luz);
  const custom = $derived(L.efeito === 0);
  const isActive = $derived(app.editando === app.ativo);
  let showLive = $state(false);
  let tool = $state<"pincel" | "balde" | "gotas">("pincel");
  let brush = $state("#8b6cff");
  let painted = $state<string[] | null>(null);

  onMount(() => () => live("leds", false));
  $effect(() => {
    live("leds", showLive && isActive);
  });

  const colors = $derived(painted ?? v.teclas.map((k) => k.cor));

  // efeitos: categoria visual da prévia
  const KIND: Record<number, string> = {
    0: "custom", 1: "spectrum", 2: "wave", 3: "static", 4: "breath", 5: "twinkle", 6: "wave", 7: "vwave", 8: "vwave",
    9: "spin", 10: "spin", 11: "sway", 12: "sway", 13: "ripple", 14: "wave", 15: "react", 16: "react", 17: "react",
    18: "wave", 19: "vwave", 20: "twinkle", 21: "twinkle", 22: "wave",
  };

  function deco(i: number) {
    const k = v.teclas[i];
    let c: string;
    if (showLive && isActive && app.leds.length > i) c = app.leds[i];
    else if (custom) c = colors[i];
    else c = L.cor_unica ? L.cor : `hsl(${(k.x / 7.25) * 300} 90% 55%)`;
    const off = c === "#000000";
    return {
      fill: off ? "#1d212b" : c.startsWith("#") ? tint(c, 0.55) : "#3a3550",
      glow: off ? undefined : c,
      label: k.nome,
    };
  }

  function paint(i: number) {
    if (!custom) return;
    if (tool === "gotas") {
      brush = colors[i];
      tool = "pincel";
      return;
    }
    const next = [...colors];
    if (tool === "balde") {
      const target = app.sel.length ? app.sel : Array.from({ length: NUM_KEYS }, (_, j) => j);
      for (const j of target) next[j] = brush;
    } else next[i] = brush;
    painted = next;
  }

  async function paintEnd() {
    if (!painted) return;
    const cores = painted;
    await edit({ op: "cores_todas", cores });
    painted = null;
  }

  function preset(name: string) {
    let c: string[] = [...v.teclas.map((k) => k.cor)];
    if (name === "tudo") c = c.map(() => brush);
    if (name === "apagar") c = c.map(() => "#000000");
    if (name === "wasd") c = c.map((_, i) => (WASD.includes(i) ? brush : "#101018"));
    if (name === "arcoiris") c = v.teclas.map((k) => hslHex((k.x / 7.25) * 330));
    if (name === "degrade")
      c = v.teclas.map((k) => {
        const t = k.y / 4;
        const a = [139, 108, 255],
          b = [46, 211, 230];
        return "#" + a.map((x, j) => Math.round(x + (b[j] - x) * t).toString(16).padStart(2, "0")).join("");
      });
    edit({ op: "cores_todas", cores: c });
  }
</script>

<div class="lt">
  <div class="left">
    <div class="card">
      <div class="row top">
        {#if custom}
          <div class="seg">
            <button class:on={tool === "pincel"} onclick={() => (tool = "pincel")}><Paintbrush size={14} /> Pincel</button>
            <button class:on={tool === "balde"} onclick={() => (tool = "balde")} title="Pinta as teclas selecionadas (ou todas)"><PaintBucket size={14} /> Balde</button>
            <button class:on={tool === "gotas"} onclick={() => (tool = "gotas")} title="Pega a cor de uma tecla"><Pipette size={14} /> Conta-gotas</button>
          </div>
          <div class="brush" style="background:{brush}" title="cor do pincel"></div>
          <span class="small muted">Pinte direto no teclado. Grava ao soltar o mouse.</span>
        {:else}
          <span class="small muted">Prévia aproximada do efeito <b>{L.efeito_nome}</b>.</span>
        {/if}
        <span class="grow"></span>
        <button class="btn sm" class:primary={showLive} disabled={!isActive} onclick={() => (showLive = !showLive)} title={isActive ? "" : "Só dá para ver os LEDs reais do perfil ativo"}>
          <Radio size={14} /> {showLive ? "Vendo LEDs reais" : "Ver LEDs reais"}
        </button>
      </div>
      <div class="kb">
        <Keyboard {deco} paint={custom && !showLive} onpaint={paint} onpaintend={paintEnd} extraLeds={app.leds.length > 30 && showLive ? [app.leds[29], app.leds[30]] : ["#fe0000", "#fe0000"]} maxHeight="460px" compact={!custom} selectable={!custom || tool === "balde"} />
      </div>
      {#if custom}
        <div class="row wrap presets">
          <span class="tiny muted">Rápido:</span>
          <button class="btn sm" onclick={() => preset("tudo")}>Tudo na cor do pincel</button>
          <button class="btn sm" onclick={() => preset("wasd")}>Destacar WASD</button>
          <button class="btn sm" onclick={() => preset("arcoiris")}>Arco-íris</button>
          <button class="btn sm" onclick={() => preset("degrade")}>Degradê</button>
          <button class="btn sm" onclick={() => preset("apagar")}>Apagar tudo</button>
        </div>
      {/if}
    </div>

    <div class="card">
      <div class="card-title"><span class="icon"><Palette size={18} /></span><h3>Efeito</h3><span class="tiny muted">{app.catalogo?.efeitos.length} efeitos</span></div>
      <div class="gallery">
        {#each app.catalogo?.efeitos ?? [] as e, i}
          <button class="fx" class:on={L.efeito === i} onclick={() => edit({ op: "luz", patch: { efeito: i } })}>
            <div class="pv {KIND[i]}" style="--c:{L.cor_unica ? L.cor : '#8b6cff'}">
              {#if KIND[i] === "custom"}
                {#each Array(14) as _, j}<span style="background:hsl({j * 26} 85% 60%)"></span>{/each}
              {/if}
            </div>
            <span class="fn">{e}</span>
          </button>
        {/each}
      </div>
    </div>
  </div>

  <aside class="card insp">
    <div class="col g16">
      {#if L.brilho === 0}
        <div class="alert"><Sun size={18} /><p class="small">Brilho em 0% — as teclas ficam apagadas.</p></div>
      {/if}
      <Slider label="Brilho" value={L.brilho} min={0} max={100} unit="%" onchange={(x) => edit({ op: "luz", patch: { brilho: x } })} />
      <Slider label="Velocidade" value={L.velocidade} min={0} max={4} hint="0 lento · 4 rápido" onchange={(x) => edit({ op: "luz", patch: { velocidade: x } })} />
      <div>
        <div class="label lb">Direção</div>
        <div class="seg full">
          {#each [[0, "Padrão"], [1, "Invertida"]] as [d, n]}
            <button class:on={L.direcao === d} onclick={() => edit({ op: "luz", patch: { direcao: d as number } })}>{n}</button>
          {/each}
        </div>
      </div>
      {#if !custom}
        <div>
          <div class="label lb">Cores do efeito</div>
          <div class="seg full">
            <button class:on={L.cor_unica} onclick={() => edit({ op: "luz", patch: { cor_unica: true } })}>Cor única</button>
            <button class:on={!L.cor_unica} onclick={() => edit({ op: "luz", patch: { cor_unica: false } })}>Multicolorido</button>
          </div>
        </div>
      {/if}
      <div class="sep0"></div>
      {#if custom}
        <div class="label">Cor do pincel</div>
        <ColorPicker value={brush} onchange={(c) => (brush = c)} />
        {#if app.sel.length}
          <SelectBar />
          <button class="btn primary" onclick={() => edit({ op: "cores", teclas: app.sel, cor: brush })}>Pintar as {app.sel.length} selecionadas</button>
        {/if}
      {:else if L.cor_unica}
        <div class="label">Cor</div>
        <ColorPicker value={L.cor} onchange={(c) => edit({ op: "luz", patch: { cor: c } })} />
      {:else}
        <p class="small muted">No modo multicolorido o próprio efeito escolhe as cores.</p>
      {/if}
    </div>
  </aside>
</div>

<style>
  .lt {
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
  .top {
    min-height: 36px;
  }
  .seg button {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .brush {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: 2px solid #fff3;
  }
  .kb {
    margin-top: 12px;
  }
  .presets {
    margin-top: 12px;
    gap: 6px;
  }
  .insp {
    position: sticky;
    top: 0;
  }
  .g16 {
    gap: 16px;
  }
  .lb {
    margin-bottom: 8px;
  }
  .sep0 {
    height: 1px;
    background: var(--line);
  }
  .gallery {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
    gap: 10px;
  }
  .fx {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: 12px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    cursor: pointer;
    text-align: left;
  }
  .fx:hover {
    border-color: var(--line-2);
  }
  .fx.on {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-bg);
  }
  .fn {
    font-size: 12.5px;
    font-weight: 600;
    padding: 0 2px 2px;
  }
  .pv {
    height: 54px;
    border-radius: 8px;
    background: #0a0c10;
    overflow: hidden;
    position: relative;
  }
  .rainbow,
  .pv.wave,
  .pv.vwave,
  .pv.sway,
  .pv.spectrum {
    background: linear-gradient(90deg, #ff3b3b, #ffb13b, #f4ff3b, #3bff6a, #3bd8ff, #5b3bff, #ff3bd8, #ff3b3b);
    background-size: 200% 100%;
  }
  .pv.wave {
    animation: slide 3s linear infinite;
  }
  .pv.vwave {
    background: linear-gradient(180deg, #ff3b3b, #ffb13b, #3bff6a, #3bd8ff, #5b3bff, #ff3b3b);
    background-size: 100% 200%;
    animation: slidev 3s linear infinite;
  }
  .pv.sway {
    animation: sway 3s ease-in-out infinite alternate;
  }
  .pv.spectrum {
    background: #ff3b3b;
    animation: hue 4s linear infinite;
  }
  .pv.static {
    background: var(--c);
    opacity: 0.9;
  }
  .pv.breath {
    background: var(--c);
    animation: breath 2.4s ease-in-out infinite;
  }
  .pv.spin {
    background: conic-gradient(from 0deg, #ff3b3b, #f4ff3b, #3bff6a, #3bd8ff, #5b3bff, #ff3b3b);
    animation: hue 3s linear infinite;
  }
  .pv.ripple {
    background: repeating-radial-gradient(circle at 50% 60%, var(--c) 0 6px, transparent 6px 16px);
    animation: ripple 1.6s linear infinite;
    background-size: 140% 140%;
  }
  .pv.twinkle {
    background:
      radial-gradient(circle at 20% 30%, #fff 0 3px, transparent 4px),
      radial-gradient(circle at 70% 60%, var(--c) 0 4px, transparent 5px),
      radial-gradient(circle at 45% 80%, #3bd8ff 0 3px, transparent 4px),
      radial-gradient(circle at 85% 25%, #ffb13b 0 3px, transparent 4px),
      #0a0c10;
    animation: twinkle 1.4s steps(2) infinite;
  }
  .pv.react {
    background:
      radial-gradient(circle at 35% 50%, var(--c) 0 6px, transparent 14px),
      #0a0c10;
    animation: react 1.8s ease-out infinite;
  }
  .pv.custom {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 3px;
    padding: 6px;
  }
  .pv.custom span {
    border-radius: 3px;
  }
  @keyframes slide {
    to {
      background-position: -200% 0;
    }
  }
  @keyframes slidev {
    to {
      background-position: 0 -200%;
    }
  }
  @keyframes sway {
    to {
      background-position: 100% 0;
    }
  }
  @keyframes hue {
    to {
      filter: hue-rotate(360deg);
    }
  }
  @keyframes breath {
    50% {
      opacity: 0.15;
    }
  }
  @keyframes ripple {
    to {
      background-size: 220% 220%;
      opacity: 0.4;
    }
  }
  @keyframes twinkle {
    50% {
      opacity: 0.45;
    }
  }
  @keyframes react {
    0% {
      background-position: 0 0;
      opacity: 1;
    }
    100% {
      opacity: 0.2;
    }
  }
</style>
