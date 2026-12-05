<script lang="ts">
  import { app, perfil, editar } from "../lib/state.svelte";
  import { clamp } from "../lib/util";
  import Segmented from "../components/Segmented.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { AJUDA } from "../lib/textos";
  import type { Estagio } from "../lib/types";

  const p = $derived(perfil());
  const max = $derived(app.info?.dpi_max ?? 30000);
  const passo = $derived(app.info?.dpi_passo ?? 50);
  const nMax = $derived(app.info?.estagios_max ?? 6);
  const PADRAO = [400, 800, 1600, 3200, 6400, 12800];
  const CORES = ["#ff0000", "#0000ff", "#00ff00", "#ff00ff", "#ffff00", "#ffffff"];
  const ATALHOS = [400, 800, 1200, 1600, 3200, 6400];

  // régua em escala logarítmica (de 50 até o máximo): os valores baixos, que são os
  // mais usados, ficam espaçados
  const pos = (v: number) => (Math.log(v / 50) / Math.log(max / 50)) * 100;
  const marcas = $derived([100, 400, 800, 1600, 3200, 6400, 12800, 30000].filter((m) => m <= max));

  function arredonda(v: number) {
    return clamp(Math.round(v / passo) * passo, 50, max);
  }

  function gravar(lista: Estagio[]) {
    editar({ campo: "estagios", valor: lista });
  }

  function mudarValor(i: number, eixo: "x" | "y", texto: string) {
    if (!p) return;
    const v = arredonda(Number(texto));
    if (!Number.isFinite(v)) return;
    const lista = p.estagios.map((e) => ({ ...e }));
    lista[i][eixo] = v;
    if (!p.dpi_xy) lista[i].y = v;
    if (lista[i].x === p.estagios[i].x && lista[i].y === p.estagios[i].y) return;
    gravar(lista);
  }

  function mudarCor(i: number, cor: string) {
    if (!p || p.estagios[i].cor === cor) return;
    const lista = p.estagios.map((e) => ({ ...e }));
    lista[i].cor = cor;
    gravar(lista);
  }

  function quantidade(n: number) {
    if (!p) return;
    const lista = p.estagios.slice(0, n).map((e) => ({ ...e }));
    for (let i = lista.length; i < n; i++) lista.push({ x: PADRAO[i], y: PADRAO[i], cor: CORES[i] });
    gravar(lista);
  }

  function enter(e: KeyboardEvent) {
    if (e.key === "Enter") (e.target as HTMLInputElement).blur();
    if (e.key === "Escape") {
      const el = e.target as HTMLInputElement;
      el.value = el.defaultValue;
      el.blur();
    }
  }
</script>

{#if p}
  <div class="dpi">
    <div class="cabeca">
      <div>
        <h2>Estágios de DPI</h2>
        <p class="dim small">O botão de DPI embaixo do mouse passa de um estágio para o próximo. Clique em "usar" para escolher o estágio agora.</p>
      </div>
      <div class="row">
        <span class="tag">quantos</span>
        <Segmented
          label="Quantidade de estágios"
          options={Array.from({ length: nMax }, (_, i) => ({ value: i + 1, label: String(i + 1) }))}
          value={p.estagios.length}
          onchange={quantidade}
        />
      </div>
    </div>

    <div class="regua" aria-hidden="true">
      <div class="linha"></div>
      {#each marcas as m}
        <span class="marca" style:left="{pos(m)}%"><i></i><b class="num">{m >= 1000 ? `${m / 1000}k` : m}</b></span>
      {/each}
      {#each p.estagios as e, i}
        <span class="pino" class:ativo={i === p.dpi_ativo} style:left="{pos(e.x)}%" style:--c={e.cor} title="Estágio {i + 1}: {e.x}">
          <span class="num">{i + 1}</span>
        </span>
      {/each}
    </div>

    <table>
      <thead>
        <tr>
          <th class="tag">cor</th>
          <th class="tag">estágio</th>
          <th class="tag">{p.dpi_xy ? "horizontal (X)" : "DPI"}</th>
          {#if p.dpi_xy}<th class="tag">vertical (Y)</th>{/if}
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each p.estagios as e, i (i)}
          <tr class:ativo={i === p.dpi_ativo}>
            <td>
              <label class="cor" style:background={e.cor} title="Cor do estágio {i + 1}">
                <input type="color" value={e.cor} onchange={(ev) => mudarCor(i, (ev.target as HTMLInputElement).value)} />
              </label>
            </td>
            <td class="num">{i + 1}</td>
            <td>
              <input type="number" min="50" max={max} step={passo} value={e.x} onkeydown={enter} onchange={(ev) => mudarValor(i, "x", (ev.target as HTMLInputElement).value)} />
            </td>
            {#if p.dpi_xy}
              <td>
                <input type="number" min="50" max={max} step={passo} value={e.y} onkeydown={enter} onchange={(ev) => mudarValor(i, "y", (ev.target as HTMLInputElement).value)} />
              </td>
            {/if}
            <td class="acoes">
              {#if i === p.dpi_ativo}
                <span class="agora">em uso</span>
              {:else}
                <button class="btn small" onclick={() => editar({ campo: "dpi_ativo", valor: i })}>usar</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>

    <div class="atalhos">
      <span class="tag">valor rápido para o estágio em uso</span>
      <div class="row">
        {#each ATALHOS as v}
          <button class="btn small num" class:igual={p.estagios[p.dpi_ativo]?.x === v} onclick={() => mudarValor(p.dpi_ativo, "x", String(v))}>{v}</button>
        {/each}
      </div>
    </div>

    <section class="xy">
      <div>
        <h3>DPI separado para X e Y</h3>
        <p class="dim small">{AJUDA.dpi_xy}</p>
      </div>
      <Toggle label="DPI separado para X e Y" checked={p.dpi_xy} onchange={(v) => editar({ campo: "dpi_xy", valor: v })} />
    </section>
  </div>
{:else}
  <p class="dim">Lendo as configurações…</p>
{/if}

<style>
  .dpi {
    max-width: 880px;
  }
  .cabeca {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 24px;
  }
  .cabeca p {
    max-width: 460px;
    margin-top: 3px;
  }

  .regua {
    position: relative;
    height: 74px;
    margin: 26px 14px 10px;
  }
  .linha {
    position: absolute;
    left: 0;
    right: 0;
    top: 40px;
    height: 2px;
    background: var(--ink);
  }
  .marca {
    position: absolute;
    top: 36px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .marca i {
    width: 1px;
    height: 10px;
    background: var(--ink);
  }
  .marca b {
    margin-top: 6px;
    font-size: 10.5px;
    font-weight: 400;
    color: var(--ink-3);
  }
  .pino {
    position: absolute;
    top: 4px;
    transform: translateX(-50%);
    width: 24px;
    height: 30px;
    display: grid;
    place-items: center;
    padding-bottom: 6px;
    background: var(--sheet);
    border: 1.5px solid var(--ink);
    border-radius: 4px 4px 4px 4px;
    font-size: 11.5px;
    font-weight: 600;
    clip-path: polygon(0 0, 100% 0, 100% 78%, 50% 100%, 0 78%);
  }
  .pino::before {
    content: "";
    position: absolute;
    left: 3px;
    right: 3px;
    top: 3px;
    height: 3px;
    background: var(--c);
    border-radius: 1px;
  }
  .pino.ativo {
    background: var(--signal);
    color: var(--on-signal);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 10px;
  }
  th {
    text-align: left;
    font-weight: 500;
    padding: 0 10px 8px 0;
    border-bottom: 1px solid var(--rule);
  }
  td {
    padding: 8px 10px 8px 0;
    border-bottom: 1px solid var(--rule);
  }
  tr.ativo td {
    background: color-mix(in srgb, var(--signal) 14%, transparent);
  }
  tr.ativo td:first-child {
    box-shadow: inset 3px 0 var(--signal);
  }
  td:first-child {
    width: 52px;
    padding-left: 10px;
  }
  td.num {
    width: 70px;
    font-weight: 600;
  }
  td input {
    width: 120px;
  }
  .acoes {
    text-align: right;
    padding-right: 10px;
  }
  .agora {
    font-family: var(--mono);
    font-size: 11px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .cor {
    display: block;
    width: 26px;
    height: 26px;
    border-radius: 4px;
    border: 1px solid color-mix(in srgb, var(--ink) 30%, transparent);
    cursor: pointer;
    position: relative;
    overflow: hidden;
  }
  .cor input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }

  .atalhos {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 16px 0;
    border-bottom: 1px solid var(--rule);
  }
  .atalhos .row {
    gap: 6px;
  }
  .igual {
    border-color: var(--ink);
    font-weight: 600;
  }
  .xy {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    padding: 18px 0;
  }
</style>
