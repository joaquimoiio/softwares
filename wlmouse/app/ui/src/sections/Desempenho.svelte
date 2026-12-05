<script lang="ts">
  import { app, perfil, editar } from "../lib/state.svelte";
  import { fmtHz } from "../lib/util";
  import Segmented from "../components/Segmented.svelte";
  import Slider from "../components/Slider.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { AJUDA } from "../lib/textos";

  const p = $derived(perfil());
  const info = $derived(app.info);

  // no cabo e no receptor 1K o mouse não passa de 1000 Hz
  const pollings = $derived(
    (info?.polling_opcoes ?? [125, 250, 500, 1000, 2000, 4000, 8000]).map((hz) => ({
      value: hz,
      label: fmtHz(hz),
      title: `${hz} Hz`,
    })),
  );
  const lods = $derived((info?.lod_opcoes ?? [0.7, 1, 2]).map((mm) => ({ value: mm, label: `${String(mm).replace(".", ",")} mm` })));

  type Chave = "motion_sync" | "alta_velocidade" | "turbo" | "ripple" | "snap" | "combinacao";
  const CHAVES: { campo: Chave; nome: string }[] = [
    { campo: "motion_sync", nome: "Motion Sync" },
    { campo: "alta_velocidade", nome: "Modo de alta velocidade" },
    { campo: "turbo", nome: "Modo turbo" },
    { campo: "ripple", nome: "Controle de ondulação (ripple)" },
    { campo: "snap", nome: "Correção de linha reta (angle snap)" },
    { campo: "combinacao", nome: "Atalhos de combinação de botões" },
  ];
</script>

{#if p}
  <div class="lista">
    <section class="item">
      <div class="texto">
        <h3>Taxa de atualização <span class="tag">polling</span></h3>
        <p class="dim small">{AJUDA.polling}</p>
        {#if p.polling >= 4000}<p class="nota small">Em {p.polling} Hz a bateria dura bem menos. Para o dia a dia, 1000 Hz basta.</p>{/if}
      </div>
      <div class="ctrl">
        <Segmented label="Taxa de atualização em Hz" options={pollings} value={p.polling} onchange={(v) => editar({ campo: "polling", valor: v })} />
        <span class="tag">Hz</span>
      </div>
    </section>

    <section class="item">
      <div class="texto">
        <h3>Altura de corte <span class="tag">LOD</span></h3>
        <p class="dim small">{AJUDA.lod}</p>
      </div>
      <div class="ctrl">
        <Segmented label="Altura de corte" options={lods} value={p.lod} onchange={(v) => editar({ campo: "lod", valor: v })} />
      </div>
    </section>

    <section class="item">
      <div class="texto">
        <h3>Atraso do clique <span class="tag">debounce</span></h3>
        <p class="dim small">{AJUDA.debounce}</p>
      </div>
      <div class="ctrl largo">
        <Slider label="Atraso do clique em milissegundos" min={0} max={15} value={p.debounce} marks={[0, 5, 10, 15]} format={(v) => `${v} ms`} onchange={(v) => editar({ campo: "debounce", valor: v })} />
      </div>
    </section>

    <section class="item">
      <div class="texto">
        <h3>Dormir depois de</h3>
        <p class="dim small">{AJUDA.sono}</p>
        {#if p.sono === 0}<p class="nota small">{AJUDA.sono_nunca}</p>{/if}
      </div>
      <div class="ctrl largo sono">
        <Slider label="Minutos sem uso até dormir" min={1} max={30} value={p.sono || 30} disabled={p.sono === 0} marks={[1, 10, 20, 30]} format={(v) => (p.sono === 0 ? "nunca" : `${v} min`)} onchange={(v) => editar({ campo: "sono", valor: v })} />
        <label class="nunca small">
          <input type="checkbox" checked={p.sono === 0} onchange={(e) => editar({ campo: "sono", valor: (e.target as HTMLInputElement).checked ? 0 : 10 })} />
          nunca dormir
        </label>
      </div>
    </section>

    <section class="item">
      <div class="texto">
        <h3>Correção de ângulo <span class="tag">angle tune</span></h3>
        <p class="dim small">{AJUDA.angulo}</p>
      </div>
      <div class="ctrl largo angulo">
        <svg viewBox="-24 -24 48 48" width="48" height="48" aria-hidden="true">
          <line x1="-22" y1="0" x2="22" y2="0" stroke="var(--rule-2)" stroke-dasharray="2 3" />
          <line x1="-22" y1="0" x2="22" y2="0" stroke="var(--ink)" stroke-width="2.2" stroke-linecap="round" transform="rotate({-p.angulo})" />
        </svg>
        <Slider label="Correção de ângulo em graus" min={-30} max={30} value={p.angulo} marks={[-30, -15, 0, 15, 30]} format={(v) => `${v > 0 ? "+" : ""}${v}°`} onchange={(v) => editar({ campo: "angulo", valor: v })} />
      </div>
    </section>

    {#each CHAVES as c}
      <section class="item">
        <div class="texto">
          <h3>{c.nome}</h3>
          <p class="dim small">{AJUDA[c.campo]}</p>
          {#if c.campo === "turbo" && !p.alta_velocidade}<p class="faint small">Ligue o modo de alta velocidade primeiro.</p>{/if}
          {#if c.campo === "alta_velocidade" && p.alta_velocidade && p.turbo}<p class="faint small">Desligar aqui também desliga o turbo.</p>{/if}
        </div>
        <div class="ctrl">
          <Toggle label={c.nome} checked={p[c.campo]} disabled={c.campo === "turbo" && !p.alta_velocidade && !p.turbo} onchange={(v) => editar({ campo: c.campo, valor: v })} />
        </div>
      </section>
    {/each}
  </div>
{:else}
  <p class="dim">Lendo as configurações…</p>
{/if}

<style>
  .lista {
    max-width: 880px;
  }
  .item {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 28px;
    align-items: center;
    padding: 18px 0;
    border-bottom: 1px solid var(--rule);
  }
  .item:first-child {
    padding-top: 4px;
  }
  .texto {
    max-width: 470px;
  }
  h3 {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 3px;
  }
  .ctrl {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-self: end;
  }
  .ctrl.largo {
    width: 300px;
  }
  .angulo {
    gap: 14px;
  }
  .sono {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .nunca {
    display: flex;
    align-items: center;
    gap: 6px;
    align-self: flex-end;
    color: var(--ink-2);
  }
  .nota {
    margin-top: 6px;
    color: var(--warn);
  }
</style>
