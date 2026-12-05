<script lang="ts">
  interface Props {
    label: string;
    hint?: string;
    value: boolean;
    disabled?: boolean;
    onchange: (v: boolean) => void;
  }
  let { label, hint, value, disabled = false, onchange }: Props = $props();
</script>

<button class="toggle" class:on={value} {disabled} onclick={() => onchange(!value)} role="switch" aria-checked={value}>
  <span class="txt">
    <span class="name">{label}</span>
    {#if hint}<span class="tiny muted">{hint}</span>{/if}
  </span>
  <span class="sw"><span class="knob"></span></span>
</button>

<style>
  .toggle {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 0;
    padding: 8px 0;
    cursor: pointer;
  }
  .toggle:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .txt {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name {
    font-weight: 600;
  }
  .sw {
    width: 42px;
    height: 24px;
    border-radius: 999px;
    background: var(--line-2);
    position: relative;
    transition: background 0.15s;
    flex-shrink: 0;
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.15s;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
  }
  .on .sw {
    background: var(--accent);
  }
  .on .knob {
    transform: translateX(18px);
  }
</style>
