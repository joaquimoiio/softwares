<script lang="ts">
  let { nivel, carregando = false }: { nivel: number | null; carregando?: boolean } = $props();
  const baixo = $derived(nivel !== null && nivel <= 15 && !carregando);
  const segs = $derived(nivel === null ? 0 : Math.ceil(nivel / 20));
</script>

<div class="bat" class:baixo title={nivel === null ? "Bateria desconhecida" : `Bateria ${nivel}%${carregando ? ", carregando" : ""}`}>
  <span class="corpo">
    {#each [0, 1, 2, 3, 4] as i}
      <i class:on={i < segs}></i>
    {/each}
  </span>
  <span class="num">{nivel === null ? "—" : `${nivel}%`}</span>
  {#if carregando}
    <svg width="9" height="13" viewBox="0 0 9 13" aria-label="carregando"><path d="M5.5 0L0 7.2h3.6L3 13l6-7.6H5.2z" fill="currentColor" /></svg>
  {/if}
</div>

<style>
  .bat {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
  }
  .corpo {
    position: relative;
    display: inline-flex;
    gap: 1.5px;
    padding: 2px;
    border: 1.5px solid var(--ink-2);
    border-radius: 3px;
  }
  .corpo::after {
    content: "";
    position: absolute;
    right: -4px;
    top: 3px;
    width: 2px;
    height: 5px;
    background: var(--ink-2);
    border-radius: 0 1px 1px 0;
  }
  i {
    width: 4px;
    height: 7px;
    background: var(--rule);
  }
  i.on {
    background: var(--ink);
  }
  .baixo i.on {
    background: var(--danger);
  }
  .baixo .num {
    color: var(--danger);
  }
</style>
