<script lang="ts">
  import type { Snippet } from "svelte";
  import { X } from "@lucide/svelte";

  interface Props {
    title: string;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    width?: string;
  }
  let { title, onclose, children, footer, width = "560px" }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="backdrop" onpointerdown={(e) => e.target === e.currentTarget && onclose()} role="presentation">
  <div class="modal" style:width role="dialog" aria-label={title}>
    <div class="head">
      <h2>{title}</h2>
      <button class="btn ghost icon-only sm" onclick={onclose} aria-label="Fechar"><X size={18} /></button>
    </div>
    <div class="body">{@render children()}</div>
    {#if footer}<div class="foot">{@render footer()}</div>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(4, 5, 8, 0.65);
    backdrop-filter: blur(3px);
    display: grid;
    place-items: center;
    z-index: 50;
    animation: fadein 0.12s;
  }
  .modal {
    max-width: calc(100vw - 80px);
    max-height: calc(100vh - 80px);
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--line-2);
    border-radius: 18px;
    box-shadow: var(--shadow);
  }
  .head {
    display: flex;
    align-items: center;
    padding: 18px 20px 10px;
  }
  .head h2 {
    flex: 1;
  }
  .body {
    padding: 8px 20px 18px;
    overflow: auto;
    user-select: text;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 20px;
    border-top: 1px solid var(--line);
  }
</style>
