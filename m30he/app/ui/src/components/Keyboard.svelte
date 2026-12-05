<script lang="ts" module>
  export interface KeyDeco {
    /** cor do topo da tecla */
    fill?: string;
    /** cor do texto (automática se omitida) */
    ink?: string;
    label?: string;
    sub?: string;
    badge?: string;
    badgeColor?: string;
    /** brilho do LED por baixo */
    glow?: string;
    /** 0..1 — barra de profundidade */
    depth?: number;
    /** 0..1 — linha de acionamento */
    marker?: number;
    /** 0..1 — pico */
    peak?: number;
    outline?: string;
    dim?: boolean;
    dot?: string;
  }
</script>

<script lang="ts">
  import { app, select } from "../lib/state.svelte";

  interface Props {
    deco: (i: number) => KeyDeco;
    selectable?: boolean;
    /** modo pincel: arrastar sobre as teclas chama onpaint */
    paint?: boolean;
    onpaint?: (i: number) => void;
    onpaintend?: () => void;
    onkeyclick?: (i: number, e: PointerEvent) => void;
    extraLeds?: string[] | null;
    maxHeight?: string;
    compact?: boolean;
  }

  let { deco, selectable = true, paint = false, onpaint, onpaintend, onkeyclick, extraLeds = null, maxHeight = "100%", compact = false }: Props = $props();

  const layout = $derived(app.catalogo?.layout ?? []);
  const PAD = 0.42;
  const W = 7.25;
  const H = 5;
  const GAP = 0.07;
  const vb = `${-PAD - 0.28} ${-PAD} ${W + 2 * PAD + 0.28} ${H + 2 * PAD}`;

  let svg: SVGSVGElement | undefined = $state();
  let drag: { x0: number; y0: number; x1: number; y1: number; add: boolean } | null = $state(null);
  let painting = $state(false);
  let hover: number | null = $state(null);

  function toUnits(e: PointerEvent) {
    const pt = svg!.createSVGPoint();
    pt.x = e.clientX;
    pt.y = e.clientY;
    const p = pt.matrixTransform(svg!.getScreenCTM()!.inverse());
    return { x: p.x, y: p.y };
  }

  function keyDown(i: number, e: PointerEvent) {
    e.stopPropagation();
    if (paint) {
      painting = true;
      onpaint?.(i);
      (e.target as Element).releasePointerCapture?.(e.pointerId);
      return;
    }
    if (onkeyclick) {
      onkeyclick(i, e);
      return;
    }
    if (!selectable) return;
    if (e.ctrlKey || e.metaKey) select([i], "toggle");
    else if (e.shiftKey) select([i], "add");
    else select([i], "set");
  }

  function keyEnter(i: number) {
    hover = i;
    if (paint && painting) onpaint?.(i);
  }

  function bgDown(e: PointerEvent) {
    if (paint || !selectable || onkeyclick) return;
    const p = toUnits(e);
    drag = { x0: p.x, y0: p.y, x1: p.x, y1: p.y, add: e.ctrlKey || e.shiftKey || e.metaKey };
    svg!.setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const p = toUnits(e);
    drag.x1 = p.x;
    drag.y1 = p.y;
  }

  function up() {
    if (painting) {
      painting = false;
      onpaintend?.();
    }
    if (!drag) return;
    const [x0, x1] = [Math.min(drag.x0, drag.x1), Math.max(drag.x0, drag.x1)];
    const [y0, y1] = [Math.min(drag.y0, drag.y1), Math.max(drag.y0, drag.y1)];
    const hit = layout.map((k, i) => ({ k, i })).filter(({ k }) => k.x < x1 && k.x + k.w > x0 && k.y < y1 && k.y + 1 > y0).map(({ i }) => i);
    if (Math.abs(x1 - x0) < 0.05 && Math.abs(y1 - y0) < 0.05) {
      if (!drag.add) select([], "set");
    } else select(hit, drag.add ? "add" : "set");
    drag = null;
  }

  function ink(fill: string | undefined): string {
    if (!fill || !fill.startsWith("#") || fill.length < 7) return "var(--text)";
    const r = parseInt(fill.slice(1, 3), 16),
      g = parseInt(fill.slice(3, 5), 16),
      b = parseInt(fill.slice(5, 7), 16);
    return (r * 299 + g * 587 + b * 114) / 1000 > 150 ? "#11131a" : "#f3f5fa";
  }

  const sel = $derived(new Set(app.sel));
</script>

<svelte:window onpointerup={up} />

<svg
  bind:this={svg}
  viewBox={vb}
  class="kb"
  class:paint
  style:max-height={maxHeight}
  onpointerdown={bgDown}
  onpointermove={move}
  role="application"
  aria-label="Teclado M30 HE"
>
  <defs>
    <filter id="glow" x="-50%" y="-50%" width="200%" height="200%">
      <feGaussianBlur stdDeviation="0.12" />
    </filter>
    <linearGradient id="case" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#1c212c" />
      <stop offset="1" stop-color="#12161e" />
    </linearGradient>
    <linearGradient id="depthGrad" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#2ed3e6" stop-opacity="0.85" />
      <stop offset="1" stop-color="#8b6cff" stop-opacity="0.9" />
    </linearGradient>
  </defs>

  <!-- gabinete -->
  <rect x={-PAD - 0.28} y={-PAD} width={W + 2 * PAD + 0.28} height={H + 2 * PAD} rx="0.38" fill="url(#case)" stroke="#2a3140" stroke-width="0.025" />
  <rect x={-PAD - 0.28 + 0.06} y={-PAD + 0.06} width={W + 2 * PAD + 0.16} height={H + 2 * PAD - 0.12} rx="0.33" fill="none" stroke="rgba(255,255,255,0.035)" stroke-width="0.02" />

  <!-- faixa lateral com os LEDs 29/30 -->
  {#if extraLeds}
    <g class="strip">
      <title>LEDs 29 e 30 (faixa lateral): {extraLeds[0]} / {extraLeds[1]} — ficam fora do motor de efeitos</title>
      {#each [0, 1] as j}
        <rect x={-PAD - 0.17} y={0.05 + j * 1.0} width="0.11" height="0.9" rx="0.05" fill={extraLeds[j] ?? "#333"} filter="url(#glow)" opacity="0.9" />
        <rect x={-PAD - 0.17} y={0.05 + j * 1.0} width="0.11" height="0.9" rx="0.05" fill={extraLeds[j] ?? "#333"} />
      {/each}
    </g>
  {/if}

  {#each layout as k, i (i)}
    {@const d = deco(i)}
    {@const x = k.x + GAP / 2}
    {@const y = k.y + GAP / 2}
    {@const w = k.w - GAP}
    {@const h = 1 - GAP}
    {@const top = d.fill ?? "#272d3b"}
    {@const isSel = sel.has(i)}
    <g
      class="key"
      class:sel={isSel}
      class:dim={d.dim}
      onpointerdown={(e) => keyDown(i, e)}
      onpointerenter={() => keyEnter(i)}
      onpointerleave={() => (hover = hover === i ? null : hover)}
      role="button"
      tabindex="-1"
      aria-label={k.name}
    >
      {#if d.glow}
        <rect x={x - 0.02} y={y - 0.02} width={w + 0.04} height={h + 0.04} rx="0.16" fill={d.glow} filter="url(#glow)" opacity="0.85" />
      {/if}
      <!-- base -->
      <rect {x} {y} width={w} height={h} rx="0.14" fill="#0f1218" stroke={isSel ? "var(--accent-2)" : (d.outline ?? "#2b3242")} stroke-width={isSel ? 0.055 : 0.02} />
      <!-- topo -->
      <rect x={x + 0.07} y={y + 0.05} width={w - 0.14} height={h - 0.17} rx="0.1" fill={top} class="cap" />
      <rect x={x + 0.07} y={y + 0.05} width={w - 0.14} height={(h - 0.17) * 0.5} rx="0.1" fill="url(#shine)" opacity="0.6" />
      {#if d.depth !== undefined && d.depth > 0}
        <clipPath id="clip{i}"><rect x={x + 0.07} y={y + 0.05} width={w - 0.14} height={h - 0.17} rx="0.1" /></clipPath>
        <rect clip-path="url(#clip{i})" x={x + 0.07} y={y + 0.05} width={w - 0.14} height={(h - 0.17) * Math.min(1, d.depth)} fill="url(#depthGrad)" opacity="0.75" />
      {/if}
      {#if d.peak !== undefined && d.peak > 0}
        <line x1={x + 0.1} x2={x + w - 0.1} y1={y + 0.05 + (h - 0.17) * Math.min(1, d.peak)} y2={y + 0.05 + (h - 0.17) * Math.min(1, d.peak)} stroke="#fff" stroke-opacity="0.5" stroke-width="0.015" stroke-dasharray="0.04 0.03" />
      {/if}
      {#if d.marker !== undefined}
        <line x1={x + 0.07} x2={x + w - 0.07} y1={y + 0.05 + (h - 0.17) * d.marker} y2={y + 0.05 + (h - 0.17) * d.marker} stroke="var(--warn)" stroke-width="0.022" />
      {/if}
      <text x={x + w / 2} y={y + (d.sub ? 0.4 : 0.47)} class="lbl" class:long={(d.label ?? k.name).length > 6} fill={d.ink ?? ink(top)} text-anchor="middle" dominant-baseline="middle">{d.label ?? k.name}</text>
      {#if d.sub}
        <text x={x + w / 2} y={y + 0.66} class="sub" fill={d.ink ?? ink(top)} text-anchor="middle" dominant-baseline="middle">{d.sub}</text>
      {/if}
      {#if d.badge}
        <rect x={x + w - 0.42} y={y + 0.1} width="0.32" height="0.17" rx="0.06" fill={d.badgeColor ?? "var(--accent)"} />
        <text x={x + w - 0.26} y={y + 0.19} class="badge" text-anchor="middle" dominant-baseline="middle">{d.badge}</text>
      {/if}
      {#if d.dot}
        <circle cx={x + 0.2} cy={y + 0.2} r="0.055" fill={d.dot} />
      {/if}
    </g>
  {/each}

  <linearGradient id="shine" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#fff" stop-opacity="0.07" />
    <stop offset="1" stop-color="#fff" stop-opacity="0" />
  </linearGradient>

  {#if drag}
    <rect
      x={Math.min(drag.x0, drag.x1)}
      y={Math.min(drag.y0, drag.y1)}
      width={Math.abs(drag.x1 - drag.x0)}
      height={Math.abs(drag.y1 - drag.y0)}
      fill="rgba(139,108,255,0.12)"
      stroke="var(--accent-2)"
      stroke-width="0.02"
      stroke-dasharray="0.06 0.04"
    />
  {/if}
</svg>
{#if !compact}
  <div class="hint tiny muted">
    {#if paint}
      Clique ou arraste sobre as teclas para pintar
    {:else if selectable && !onkeyclick}
      Clique para escolher · <span class="kbd">Ctrl</span> + clique soma · arraste para selecionar várias
    {/if}
  </div>
{/if}

<style>
  .kb {
    width: 100%;
    height: auto;
    display: block;
    touch-action: none;
  }
  .kb.paint {
    cursor: crosshair;
  }
  .key {
    cursor: pointer;
  }
  .key .cap {
    transition: fill 0.15s;
  }
  .key:hover .cap {
    filter: brightness(1.18);
  }
  .key.dim {
    opacity: 0.35;
  }
  .lbl {
    font-size: 0.22px;
    font-weight: 650;
    pointer-events: none;
  }
  .lbl.long {
    font-size: 0.17px;
  }
  .sub {
    font-size: 0.15px;
    font-weight: 550;
    opacity: 0.75;
    pointer-events: none;
  }
  .badge {
    font-size: 0.1px;
    font-weight: 800;
    fill: #fff;
    pointer-events: none;
  }
  .strip {
    pointer-events: all;
  }
  .hint {
    text-align: center;
    margin-top: 8px;
  }
</style>
