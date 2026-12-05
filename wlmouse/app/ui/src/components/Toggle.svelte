<script lang="ts">
  let {
    checked,
    disabled = false,
    label = "",
    onchange,
  }: { checked: boolean; disabled?: boolean; label?: string; onchange: (v: boolean) => void } = $props();
</script>

<button
  class="toggle"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="knob"></span>
</button>

<style>
  .toggle {
    position: relative;
    flex: none;
    width: 38px;
    height: 20px;
    border-radius: 4px;
    border: 1px solid var(--rule-2);
    background: var(--sheet-2);
    padding: 0;
    transition: background 0.12s, border-color 0.12s;
  }
  .knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 2px;
    background: var(--ink-3);
    transition: transform 0.14s ease, background 0.12s;
  }
  .on {
    background: var(--ink);
    border-color: var(--ink);
  }
  .on .knob {
    transform: translateX(18px);
    background: var(--signal);
  }
  .toggle:disabled {
    opacity: 0.4;
  }
</style>
