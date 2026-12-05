<script lang="ts" generics="T extends string | number">
  type Opt = { value: T; label: string; title?: string; disabled?: boolean };
  let {
    options,
    value,
    disabled = false,
    onchange,
    label = "",
  }: { options: Opt[]; value: T | null; disabled?: boolean; onchange: (v: T) => void; label?: string } = $props();
</script>

<div class="seg" role="radiogroup" aria-label={label}>
  {#each options as o (o.value)}
    <button
      role="radio"
      aria-checked={value === o.value}
      class:sel={value === o.value}
      title={o.title}
      disabled={disabled || o.disabled}
      onclick={() => value !== o.value && onchange(o.value)}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    background: var(--sheet);
    overflow: hidden;
  }
  button {
    height: 30px;
    min-width: 44px;
    padding: 0 11px;
    border: 0;
    border-left: 1px solid var(--rule);
    background: transparent;
    font-family: var(--mono);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }
  button:first-child {
    border-left: 0;
  }
  button:hover:not(:disabled):not(.sel) {
    background: var(--sheet-2);
  }
  .sel {
    background: var(--signal);
    color: var(--on-signal);
    font-weight: 600;
  }
  button:disabled:not(.sel) {
    color: var(--ink-3);
    opacity: 0.55;
  }
</style>
