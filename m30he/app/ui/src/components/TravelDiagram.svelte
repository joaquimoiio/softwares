<script lang="ts">
  import type { Trigger } from "../lib/types";

  interface Props {
    t: Trigger;
    max: number;
    /** profundidade ao vivo (mm) */
    depth?: number | null;
    onactuation: (mm: number) => void;
    height?: number;
  }
  let { t, max, depth = null, onactuation, height = 340 }: Props = $props();

  let dragVal: number | null = $state(null);
  const act = $derived(dragVal ?? t.acionamento);
  const rt = $derived(t.modo !== "normal");
  const H = $derived(height);
  const top = 26;
  const bot = $derived(H - 22);
  const y = (mm: number) => top + (mm / max) * (bot - top);
  let svg: SVGSVGElement | undefined = $state();

  function fromY(clientY: number) {
    const r = svg!.getBoundingClientRect();
    const py = ((clientY - r.top) / r.height) * H;
    const v = ((py - top) / (bot - top)) * max;
    return Math.round(Math.min(max, Math.max(0.1, v)) * 100) / 100;
  }

  function down(e: PointerEvent) {
    svg!.setPointerCapture(e.pointerId);
    dragVal = fromY(e.clientY);
  }
  function move(e: PointerEvent) {
    if (dragVal !== null) dragVal = fromY(e.clientY);
  }
  function up() {
    if (dragVal !== null) {
      const v = dragVal;
      dragVal = null;
      if (Math.abs(v - t.acionamento) >= 0.005) onactuation(v);
    }
  }
  const ticks = $derived(Array.from({ length: Math.floor(max * 2) + 1 }, (_, i) => i * 0.5));
</script>

<svg bind:this={svg} viewBox="0 0 300 {H}" class="td" onpointerdown={down} onpointermove={move} onpointerup={up} role="slider" aria-valuenow={act} tabindex="-1">
  <!-- régua -->
  {#each ticks as tk}
    <line x1="44" x2="52" y1={y(tk)} y2={y(tk)} stroke="#3a4255" />
    <text x="38" y={y(tk)} class="tk" text-anchor="end" dominant-baseline="middle">{tk.toFixed(1)}</text>
  {/each}
  <text x="38" y="10" class="tk" text-anchor="end">mm</text>

  <!-- haste do switch -->
  <rect x="70" y={top} width="64" height={bot - top} rx="10" fill="#161a23" stroke="#2c3344" />
  <!-- zonas mortas -->
  {#if t.zm_press > 0}
    <rect x="70" y={top} width="64" height={y(t.zm_press) - top} rx="8" fill="rgba(255,194,75,0.18)" />
    <text x="146" y={(top + y(t.zm_press)) / 2} class="zl" dominant-baseline="middle">zona morta {t.zm_press.toFixed(2)}</text>
  {/if}
  {#if t.zm_solta > 0}
    <rect x="70" y={y(max - t.zm_solta)} width="64" height={bot - y(max - t.zm_solta)} rx="8" fill="rgba(255,194,75,0.18)" />
    <text x="146" y={(bot + y(max - t.zm_solta)) / 2} class="zl" dominant-baseline="middle">zona morta {t.zm_solta.toFixed(2)}</text>
  {/if}
  <!-- profundidade ao vivo -->
  {#if depth !== null && depth > 0}
    <rect x="74" y={top + 2} width="56" height={Math.max(0, y(Math.min(depth, max)) - top - 2)} rx="7" fill="url(#tdg)" opacity="0.8" />
    <text x="102" y={y(Math.min(depth, max)) + 13} class="dl" text-anchor="middle">{depth.toFixed(2)}</text>
  {/if}
  <defs>
    <linearGradient id="tdg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#2ed3e6" stop-opacity="0.3" />
      <stop offset="1" stop-color="#2ed3e6" stop-opacity="0.9" />
    </linearGradient>
  </defs>

  <!-- acionamento -->
  <line x1="60" x2="134" y1={y(act)} y2={y(act)} stroke="var(--accent-2)" stroke-width="3" />
  <circle cx="134" cy={y(act)} r="9" fill="#fff" stroke="var(--accent)" stroke-width="4" class="handle" />
  <text x="160" y={y(act)} class="al" dominant-baseline="middle">aciona {act.toFixed(2)} mm</text>

  <!-- rapid trigger -->
  {#if rt}
    {@const yd = y(Math.min(max, act + t.rt_desce))}
    {@const yu = y(Math.max(0, act - t.rt_sobe))}
    <g class="rt">
      <line x1="150" x2="150" y1={y(act) + 6} y2={Math.max(yd, y(act) + 18)} stroke="var(--cyan)" stroke-width="2.5" marker-end="url(#ah)" />
      <text x="160" y={y(act) + 24} class="rl" dominant-baseline="middle">↓ {t.rt_desce.toFixed(2)} reaciona</text>
      <line x1="150" x2="150" y1={y(act) - 6} y2={Math.min(yu, y(act) - 18)} stroke="var(--ok)" stroke-width="2.5" marker-end="url(#ahu)" />
      <text x="160" y={y(act) - 24} class="rl up" dominant-baseline="middle">↑ {t.rt_sobe.toFixed(2)} solta</text>
    </g>
    <defs>
      <marker id="ah" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="var(--cyan)" /></marker>
      <marker id="ahu" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="var(--ok)" /></marker>
    </defs>
  {/if}
  <text x="102" y={top - 10} class="tk" text-anchor="middle">solta (topo)</text>
  <text x="102" y={bot + 15} class="tk" text-anchor="middle">fundo · {max.toFixed(2)} mm</text>
</svg>

<style>
  .td {
    width: 100%;
    display: block;
    cursor: ns-resize;
    touch-action: none;
  }
  .tk {
    fill: var(--muted);
    font-size: 10.5px;
  }
  .zl {
    fill: var(--warn);
    font-size: 11px;
    font-weight: 600;
  }
  .al {
    fill: var(--text);
    font-size: 13px;
    font-weight: 700;
  }
  .dl {
    fill: var(--cyan);
    font-size: 11px;
    font-weight: 700;
  }
  .rl {
    fill: var(--cyan);
    font-size: 11.5px;
    font-weight: 650;
  }
  .rl.up {
    fill: var(--ok);
  }
  .handle {
    filter: drop-shadow(0 2px 4px rgba(0, 0, 0, 0.5));
  }
</style>
