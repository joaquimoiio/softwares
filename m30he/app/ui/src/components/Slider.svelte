<script lang="ts">
  interface Props {
    label: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    unit?: string;
    decimals?: number;
    hint?: string;
    mixed?: boolean;
    disabled?: boolean;
    color?: string;
    /** chamado ao soltar (grava) */
    onchange: (v: number) => void;
    /** chamado enquanto arrasta */
    oninput?: (v: number) => void;
  }
  let { label, value, min, max, step = 1, unit = "", decimals = 0, hint, mixed = false, disabled = false, color, onchange, oninput }: Props = $props();

  let local = $state(0);
  let editing = $state(false);
  $effect(() => {
    if (!editing) local = value;
  });
  const pct = $derived(((local - min) / (max - min)) * 100);

  function commit(v: number) {
    const c = Math.min(max, Math.max(min, Math.round(v / step) * step));
    local = Number(c.toFixed(decimals));
    editing = false;
    if (Math.abs(local - value) > step / 2 || mixed) onchange(local);
  }
</script>

<div class="slider" class:disabled>
  <div class="row top">
    <span class="name">{label}</span>
    {#if hint}<span class="tiny muted grow hint">{hint}</span>{:else}<span class="grow"></span>{/if}
    <div class="val">
      {#if mixed && !editing}<span class="chip warn tiny">vários</span>{/if}
      <input
        type="number"
        {min}
        {max}
        {step}
        value={local.toFixed(decimals)}
        {disabled}
        onfocus={() => (editing = true)}
        onchange={(e) => commit(parseFloat((e.target as HTMLInputElement).value))}
        onkeydown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      />
      {#if unit}<span class="unit">{unit}</span>{/if}
    </div>
  </div>
  <input
    type="range"
    {min}
    {max}
    {step}
    {disabled}
    value={local}
    style="--p:{pct}%;{color ? `--accent:${color}` : ''}"
    oninput={(e) => {
      editing = true;
      local = parseFloat((e.target as HTMLInputElement).value);
      oninput?.(local);
    }}
    onchange={(e) => commit(parseFloat((e.target as HTMLInputElement).value))}
  />
</div>

<style>
  .slider {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .slider.disabled {
    opacity: 0.5;
  }
  .top {
    gap: 8px;
  }
  .name {
    font-weight: 600;
    font-size: 13.5px;
  }
  .hint {
    text-align: right;
  }
  .val {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .val input {
    width: 74px;
    height: 30px;
    text-align: right;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
  .unit {
    color: var(--muted);
    font-size: 12.5px;
    width: 22px;
  }
  input[type="number"]::-webkit-inner-spin-button {
    opacity: 0.4;
  }
</style>
