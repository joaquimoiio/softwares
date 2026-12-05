<script lang="ts">
  import { onMount } from "svelte";
  import { app, acao } from "../lib/state.svelte";
  import { fotoReceptor } from "../lib/fotos";
  import Segmented from "../components/Segmented.svelte";
  import Slider from "../components/Slider.svelte";
  import type { Receptor } from "../lib/types";

  const tem8k = $derived(app.info?.ligacao === "receptor_8k");
  const r = $derived(app.receptor);

  let foto = $state<string | null>(null);
  onMount(() => {
    fotoReceptor().then((u) => (foto = u));
  });

  // cor sendo escolhida (antes de soltar o seletor)
  let previa = $state<string | null>(null);
  const cor = $derived(previa ?? r?.cor ?? "#f5c400");

  const EFEITOS = [
    { value: 0, label: "Apagada" },
    { value: 4, label: "Cor fixa" },
    { value: 5, label: "Respirando" },
  ];
  const CORES = ["#f5c400", "#ffffff", "#ff2a2a", "#ff7a00", "#2fd158", "#00c2ff", "#2b5cff", "#b04dff", "#ff4fa3"];

  async function gravar(m: Partial<Receptor>) {
    if (!r) return;
    const novo = { ...r, ...m };
    const lido = await acao<Receptor>("gravar_receptor", { receptor: novo });
    if (lido) app.receptor = lido;
    previa = null;
  }

  // a animação da prévia acompanha a velocidade escolhida (1 lenta … 6 rápida)
  const periodo = $derived(r ? 4.2 - (r.velocidade - 1) * 0.65 : 3);
  const opacidade = $derived(r ? 0.25 + (r.brilho / 100) * 0.75 : 1);
</script>

{#if !tem8k}
  <div class="aviso">
    <h3>A luz fica no receptor 4K/8K</h3>
    <p class="dim">
      Agora o mouse está ligado {app.info?.ligacao === "cabo" ? "pelo cabo" : app.info?.ligacao === "receptor_1k" ? "pelo receptor 1K" : "por um receptor desconhecido"}, que não tem luz. Conecte o receptor 4K/8K
      para mudar a cor dele.
    </p>
  </div>
{:else if !r}
  <p class="dim">Lendo o receptor…</p>
{:else}
  <div class="receptor">
    <figure class="previa" style:--cor={cor} style:--periodo="{periodo}s" style:--op={opacidade}>
      <div class="brilho" class:apagado={r.efeito === 0} class:respira={r.efeito === 5}></div>
      {#if foto}
        <img src={foto} alt="Receptor 4K/8K" />
      {:else}
        <svg viewBox="0 0 200 120" width="220" aria-hidden="true">
          <rect x="30" y="34" width="140" height="52" rx="10" fill="var(--ink)" />
          <rect x="44" y="74" width="112" height="4" rx="2" fill={r.efeito === 0 ? "#333" : cor} opacity={opacidade} />
        </svg>
      {/if}
      <figcaption class="tag">
        {r.efeito === 0 ? "luz apagada" : r.efeito === 5 ? `respirando · ${cor}` : cor}
      </figcaption>
    </figure>

    <div class="lista">
      <section class="item">
        <div class="texto">
          <h3>Efeito</h3>
          <p class="dim small">A luz do receptor não muda nada no mouse; é só enfeite. A configuração vale para todos os perfis.</p>
        </div>
        <Segmented label="Efeito da luz" options={EFEITOS} value={r.efeito} disabled={app.ocupado} onchange={(v) => gravar({ efeito: v })} />
      </section>

      <section class="item" class:off={r.efeito === 0}>
        <div class="texto">
          <h3>Cor</h3>
        </div>
        <div class="cores">
          {#each CORES as c}
            <button class="amostra" class:sel={r.cor === c} style:background={c} aria-label="Cor {c}" disabled={r.efeito === 0 || app.ocupado} onclick={() => gravar({ cor: c })}></button>
          {/each}
          <label class="outra" title="Outra cor">
            <input type="color" value={r.cor} disabled={r.efeito === 0 || app.ocupado}
              oninput={(e) => (previa = (e.target as HTMLInputElement).value)}
              onchange={(e) => gravar({ cor: (e.target as HTMLInputElement).value })} />
            <span class="small">outra</span>
          </label>
        </div>
      </section>

      <section class="item" class:off={r.efeito === 0}>
        <div class="texto">
          <h3>Brilho</h3>
        </div>
        <div class="largo">
          <Slider label="Brilho em porcentagem" min={0} max={100} step={5} value={r.brilho} disabled={r.efeito === 0 || app.ocupado} marks={[0, 50, 100]} format={(v) => `${v}%`} onchange={(v) => gravar({ brilho: v })} />
        </div>
      </section>

      <section class="item" class:off={r.efeito !== 5}>
        <div class="texto">
          <h3>Velocidade da respiração</h3>
          {#if r.efeito !== 5}<p class="faint small">Só vale no efeito "Respirando".</p>{/if}
        </div>
        <div class="largo">
          <Slider label="Velocidade da respiração" min={1} max={6} value={r.velocidade} disabled={r.efeito !== 5 || app.ocupado} marks={[1, 6]} format={(v) => (v === 1 ? "1 · lenta" : v === 6 ? "6 · rápida" : String(v))} onchange={(v) => gravar({ velocidade: v })} />
        </div>
      </section>
    </div>
  </div>
{/if}

<style>
  .receptor {
    display: grid;
    grid-template-columns: 280px 1fr;
    gap: 36px;
    max-width: 980px;
    align-items: start;
  }
  .previa {
    position: relative;
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    padding: 28px 16px 18px;
    border: 1px solid var(--rule);
    border-radius: var(--r);
    background: var(--stage);
    overflow: hidden;
  }
  .previa img {
    position: relative;
    width: 210px;
    height: auto;
  }
  .brilho {
    position: absolute;
    left: 50%;
    top: 46%;
    width: 220px;
    height: 120px;
    translate: -50% -50%;
    border-radius: 50%;
    background: radial-gradient(closest-side, var(--cor), transparent);
    opacity: calc(var(--op) * 0.55);
    filter: blur(14px);
    transition: opacity 0.3s, background 0.3s;
  }
  .brilho.apagado {
    opacity: 0;
  }
  .brilho.respira {
    animation: respira var(--periodo) ease-in-out infinite;
  }
  @keyframes respira {
    0%,
    100% {
      opacity: 0.04;
    }
    50% {
      opacity: calc(var(--op) * 0.6);
    }
  }
  .item {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 24px;
    align-items: center;
    padding: 18px 0;
    border-bottom: 1px solid var(--rule);
  }
  .item:first-child {
    padding-top: 4px;
  }
  .item.off h3 {
    color: var(--ink-3);
  }
  .texto p {
    max-width: 380px;
    margin-top: 2px;
  }
  .largo {
    width: 280px;
  }
  .cores {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .amostra {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid var(--rule-2);
    padding: 0;
  }
  .amostra.sel {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  .amostra:disabled {
    opacity: 0.35;
  }
  .outra {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-left: 6px;
    color: var(--ink-2);
  }
  .outra input {
    width: 30px;
    height: 26px;
    padding: 0;
    border: 1px solid var(--rule-2);
    border-radius: 4px;
    background: none;
  }
  .aviso {
    max-width: 520px;
  }
  .aviso p {
    margin-top: 4px;
  }
</style>
