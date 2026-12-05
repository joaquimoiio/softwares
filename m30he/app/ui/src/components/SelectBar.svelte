<script lang="ts">
  import { app, select, WASD, NUM_KEYS } from "../lib/state.svelte";
  import { names } from "../lib/util";

  interface Props {
    /** "iguais à selecionada": compara por esta função */
    similar?: (i: number) => string;
  }
  let { similar }: Props = $props();
  const v = $derived(app.views[app.editando]);

  function sameAs() {
    if (!similar || !app.sel.length) return;
    const ref = similar(app.sel[0]);
    select(Array.from({ length: NUM_KEYS }, (_, i) => i).filter((i) => similar!(i) === ref));
  }
</script>

<div class="sb">
  <div class="info">
    {#if app.sel.length}
      <span class="chip accent">{app.sel.length} {app.sel.length === 1 ? "tecla" : "teclas"}</span>
      <span class="small dim names">{names(v, app.sel)}</span>
    {:else}
      <span class="small muted">Nenhuma tecla selecionada</span>
    {/if}
  </div>
  <div class="row btns">
    <button class="btn sm" onclick={() => select(Array.from({ length: NUM_KEYS }, (_, i) => i))}>Todas</button>
    <button class="btn sm" onclick={() => select(WASD)}>WASD</button>
    <button class="btn sm" onclick={() => select(Array.from({ length: NUM_KEYS }, (_, i) => i).filter((i) => !app.sel.includes(i)))}>Inverter</button>
    {#if similar}
      <button class="btn sm" disabled={!app.sel.length} onclick={sameAs} title="Seleciona todas as teclas com a mesma configuração da primeira selecionada">Iguais a esta</button>
    {/if}
    <button class="btn sm ghost" disabled={!app.sel.length} onclick={() => select([])}>Limpar</button>
  </div>
</div>

<style>
  .sb {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .info {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .names {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .btns {
    gap: 6px;
  }
</style>
