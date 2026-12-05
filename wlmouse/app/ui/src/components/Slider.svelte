<script lang="ts">
  // Arrastar mostra o valor; o mouse só é gravado ao soltar (evita dezenas de gravações).
  let {
    min,
    max,
    step = 1,
    value,
    disabled = false,
    marks = [],
    format = (v: number) => String(v),
    label = "",
    onchange,
  }: {
    min: number;
    max: number;
    step?: number;
    value: number;
    disabled?: boolean;
    marks?: number[];
    format?: (v: number) => string;
    label?: string;
    onchange: (v: number) => void;
  } = $props();

  let drag = $state<number | null>(null);
  const shown = $derived(drag ?? value);
  const pct = (v: number) => ((v - min) / (max - min)) * 100;

  function commit(e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    drag = null;
    if (v !== value) onchange(v);
  }
</script>

<div class="slider" class:disabled>
  <div class="track">
    <div class="fill" style:width="{pct(shown)}%"></div>
    {#each marks as m}
      <span class="mark" style:left="{pct(m)}%"></span>
    {/each}
    <input
      type="range"
      aria-label={label}
      {min}
      {max}
      {step}
      value={shown}
      {disabled}
      oninput={(e) => (drag = Number((e.target as HTMLInputElement).value))}
      onchange={commit}
    />
  </div>
  <div class="scale">
    <span>{format(min)}</span>
    <span class="val num">{format(shown)}</span>
    <span>{format(max)}</span>
  </div>
</div>

<style>
  .slider {
    width: 100%;
  }
  .track {
    position: relative;
    height: 22px;
  }
  .track::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    top: 10px;
    height: 2px;
    background: var(--rule-2);
  }
  .fill {
    position: absolute;
    left: 0;
    top: 10px;
    height: 2px;
    background: var(--ink);
  }
  .mark {
    position: absolute;
    top: 6px;
    width: 1px;
    height: 10px;
    background: var(--rule-2);
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    margin: 0;
    background: transparent;
    -webkit-appearance: none;
    appearance: none;
  }
  input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 14px;
    height: 20px;
    border-radius: 3px;
    background: var(--signal);
    border: 1.5px solid var(--ink);
    cursor: grab;
  }
  input:active::-webkit-slider-thumb {
    cursor: grabbing;
  }
  .scale {
    display: flex;
    justify-content: space-between;
    font-family: var(--mono);
    font-size: 11px;
    color: var(--ink-3);
    margin-top: 2px;
  }
  .val {
    color: var(--ink);
    font-size: 12.5px;
    font-weight: 500;
  }
  .disabled {
    opacity: 0.45;
  }
</style>
