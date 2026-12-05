<script lang="ts">
  import { onDestroy } from "svelte";
  import { app, acao, perfil } from "../lib/state.svelte";

  const NOMES = ["Esquerdo", "Direito", "Meio", "Voltar", "Avançar"];
  const p = $derived(perfil());

  async function ligar(v: boolean) {
    const r = await acao("teste", { ligado: v });
    if (r !== null) {
      app.teste.ligado = v;
      if (v) {
        app.teste.pico = 0;
        app.teste.cliques = [];
      }
    }
  }
  onDestroy(() => {
    if (app.teste.ligado) ligar(false);
  });

  const duplos = $derived(app.teste.cliques.filter((c) => c.duplo).length);
  const alvo = $derived(p?.polling ?? 1000);
  const fracao = $derived(Math.min(1, app.teste.hz / alvo));
</script>

<div class="teste">
  <div class="cabeca">
    <div>
      <h2>Teste ao vivo</h2>
      <p class="dim small">
        Lê o mouse direto pelo USB enquanto você usa. Mostra a taxa real de atualização e acusa clique duplo acidental (dois cliques
        com menos de 80 ms), que é o sinal de que o atraso do clique está baixo demais ou de que o botão está gasto.
      </p>
    </div>
    <button class="btn" class:primary={!app.teste.ligado} onclick={() => ligar(!app.teste.ligado)}>
      {app.teste.ligado ? "Parar" : "Começar"}
    </button>
  </div>

  <div class="grade">
    <section class="medidor sheet">
      <span class="tag">taxa medida agora</span>
      <div class="valor">
        <span class="num">{app.teste.ligado ? app.teste.hz.toLocaleString("pt-BR") : "—"}</span>
        <span class="un">Hz</span>
      </div>
      <div class="barra"><i style:width="{fracao * 100}%"></i></div>
      <p class="small dim">
        {#if !app.teste.ligado}
          Clique em Começar e mexa o mouse em círculos rápidos.
        {:else if app.teste.hz === 0}
          Mexa o mouse…
        {:else}
          Configurado: {alvo.toLocaleString("pt-BR")} Hz · maior medida: {app.teste.pico.toLocaleString("pt-BR")} Hz
        {/if}
      </p>
    </section>

    <section class="botoes sheet">
      <span class="tag">botões</span>
      <div class="lista">
        {#each NOMES as n, i}
          <span class="b" class:on={app.teste.botoes & (1 << i)}>{n}</span>
        {/each}
      </div>
      <div class="cliques">
        <div class="row">
          <span class="tag">últimos cliques</span>
          {#if duplos}<span class="alerta small">{duplos} clique{duplos > 1 ? "s" : ""} duplo{duplos > 1 ? "s" : ""} suspeito{duplos > 1 ? "s" : ""}</span>{/if}
        </div>
        <ol>
          {#each app.teste.cliques.slice(0, 12) as c (c.t)}
            <li class:duplo={c.duplo}>
              <span>{NOMES[c.botao] ?? `Botão ${c.botao + 1}`}</span>
              <span class="num">{Number.isFinite(c.ms) ? `${Math.round(c.ms)} ms desde o anterior` : "primeiro"}</span>
            </li>
          {:else}
            <li class="faint">Nenhum clique ainda.</li>
          {/each}
        </ol>
      </div>
    </section>
  </div>
</div>

<style>
  .teste {
    max-width: 880px;
  }
  .cabeca {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 24px;
  }
  .cabeca p {
    max-width: 560px;
    margin-top: 3px;
  }
  .grade {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    margin-top: 20px;
  }
  .sheet {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .valor {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .valor .num {
    font-size: 48px;
    font-weight: 500;
    letter-spacing: -0.03em;
    line-height: 1;
  }
  .un {
    font-family: var(--mono);
    color: var(--ink-2);
  }
  .barra {
    height: 6px;
    background: var(--sheet-2);
    border: 1px solid var(--rule);
    border-radius: 2px;
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    background: var(--ink);
    transition: width 0.2s;
  }
  .lista {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .b {
    padding: 5px 10px;
    border: 1px solid var(--rule-2);
    border-radius: var(--r-s);
    font-size: 12.5px;
  }
  .b.on {
    background: var(--signal);
    border-color: var(--ink);
    color: var(--on-signal);
  }
  .cliques {
    margin-top: 6px;
  }
  .cliques .row {
    justify-content: space-between;
  }
  ol {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    font-size: 12.5px;
  }
  li {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
    border-bottom: 1px solid var(--rule);
  }
  li.duplo {
    color: var(--danger);
    font-weight: 600;
  }
  .alerta {
    color: var(--danger);
    font-weight: 600;
  }
</style>
