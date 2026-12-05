<script lang="ts">
  import { onDestroy } from "svelte";
  import { Gauge, Zap, MousePointerClick, Activity } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import SelectBar from "../components/SelectBar.svelte";
  import Slider from "../components/Slider.svelte";
  import Toggle from "../components/Toggle.svelte";
  import TravelDiagram from "../components/TravelDiagram.svelte";
  import { app, edit, live } from "../lib/state.svelte";
  import { heat, maxTravel, same, trigDesc } from "../lib/util";
  import type { Trigger } from "../lib/types";

  const v = $derived(app.views[app.editando]!);
  const sw = $derived(app.catalogo?.switches);
  const selKeys = $derived(app.sel.map((i) => v.teclas[i]));
  const t = $derived<Trigger | null>(selKeys[0]?.curso ?? null);
  const max = $derived(t ? maxTravel(t, sw) : 3.4);
  const mixed = (f: (t: Trigger) => unknown) => !same(selKeys, (k) => f(k.curso));
  let liveOn = $state(false);
  let link = $state(true);

  const PRESETS: { name: string; desc: string; patch: Partial<Trigger> }[] = [
    { name: "Competitivo", desc: "RT 0,30 · ±0,15", patch: { modo: "rt", acionamento: 0.3, rt_desce: 0.15, rt_sobe: 0.15 } },
    { name: "Jogo equilibrado", desc: "RT 0,80 · ±0,30", patch: { modo: "rt", acionamento: 0.8, rt_desce: 0.3, rt_sobe: 0.3 } },
    { name: "Digitação", desc: "Normal 2,00", patch: { modo: "normal", acionamento: 2.0 } },
    { name: "Leve", desc: "Normal 1,20", patch: { modo: "normal", acionamento: 1.2 } },
  ];

  function patch(p: Partial<Trigger>) {
    if (!app.sel.length) return;
    edit({ op: "curso", teclas: app.sel, patch: p });
  }

  async function toggleLive() {
    liveOn = !liveOn;
    await live("profundidade", liveOn);
  }
  onDestroy(() => {
    if (liveOn) live("profundidade", false);
  });

  function deco(i: number) {
    const k = v.teclas[i];
    const m = maxTravel(k.curso, sw);
    return {
      fill: heat(Math.pow(k.curso.acionamento / m, 0.55)),
      label: k.nome,
      sub: k.curso.acionamento.toFixed(2),
      badge: k.curso.modo === "rt" ? "RT" : k.curso.modo === "rt_continuo" ? "RT∞" : undefined,
      badgeColor: "var(--cyan)",
      depth: liveOn ? app.depth[i] / m : undefined,
      marker: liveOn ? k.curso.acionamento / m : undefined,
    };
  }
</script>

<div class="perf">
  <div class="left">
    <div class="card">
      <SelectBar similar={(i) => trigDesc(v.teclas[i].curso)} />
      <div class="kbwrap"><Keyboard {deco} maxHeight="500px" /></div>
      <div class="scale">
        <span class="tiny muted">acionamento:</span>
        <span class="tiny">raso</span>
        <div class="bar"></div>
        <span class="tiny">fundo</span>
        <span class="grow"></span>
        <button class="btn sm" class:primary={liveOn} onclick={toggleLive}>
          <Activity size={15} />
          {liveOn ? "Profundidade ao vivo: ligada" : "Ver profundidade ao vivo"}
        </button>
      </div>
    </div>

    <div class="grid2">
      <div class="card">
        <div class="card-title"><span class="icon"><Zap size={18} /></span><h3>Opções do perfil</h3></div>
        <Toggle
          label="Estabilidade (otimização de desconexão)"
          hint="Filtra leituras instáveis do sensor. Deixe ligada se alguma tecla “pisca” sozinha."
          value={v.desempenho.estabilidade}
          onchange={(x) => edit({ op: "desempenho", patch: { estabilidade: x } })}
        />
        <Toggle
          label="Modo ultrarrápido"
          hint="Menos filtragem, resposta mínima. Pode causar acionamentos falsos."
          value={v.desempenho.ultrarrapido}
          onchange={(x) => edit({ op: "desempenho", patch: { ultrarrapido: x } })}
        />
      </div>
      <div class="card explain">
        <div class="card-title"><span class="icon"><MousePointerClick size={18} /></span><h3>Como funciona</h3></div>
        <p class="small dim"><b>Acionamento</b>: a que profundidade a tecla “conta”. Menor = mais rápido, mas mais fácil de apertar sem querer.</p>
        <p class="small dim"><b>Rapid Trigger</b>: depois de acionar, a tecla solta assim que você sobe <i>RT ↑</i> mm e reaciona ao descer <i>RT ↓</i> mm — sem esperar voltar ao ponto fixo. Ideal para jogos.</p>
        <p class="small dim"><b>Zonas mortas</b>: ignoram o começo e o fim do curso para evitar ruído.</p>
      </div>
    </div>
  </div>

  <aside class="card insp">
    {#if !t}
      <div class="nosel">
        <Gauge size={36} />
        <h3>Escolha as teclas</h3>
        <p class="small muted">Clique numa tecla, arraste para pegar várias ou use “WASD” / “Todas”. As cores mostram o acionamento de cada uma.</p>
      </div>
    {:else}
      <div class="col g14">
        <div>
          <div class="label">Modo</div>
          <div class="seg full">
            {#each [["normal", "Normal"], ["rt", "Rapid Trigger"], ["rt_continuo", "RT contínuo"]] as [m, n]}
              <button class:on={!mixed((x) => x.modo) && t.modo === m} onclick={() => patch({ modo: m as Trigger["modo"] })}>{n}</button>
            {/each}
          </div>
          {#if t.modo === "rt_continuo"}<p class="tiny muted hint">RT contínuo: só solta de vez quando a tecla volta ao topo.</p>{/if}
        </div>

        <TravelDiagram {t} {max} depth={liveOn ? app.depth[app.sel[0]] : null} onactuation={(x) => patch({ acionamento: x })} height={270} />

        <Slider label="Acionamento" value={t.acionamento} min={0.1} max={max} step={0.01} decimals={2} unit="mm" mixed={mixed((x) => x.acionamento)} onchange={(x) => patch({ acionamento: x })} />

        <div class="rtbox" class:off={t.modo === "normal"}>
          <div class="row"><span class="label grow">Rapid Trigger</span>
            <label class="tiny muted linkc"><input type="checkbox" bind:checked={link} /> mesmo valor ↓↑</label>
          </div>
          <Slider label="Sensibilidade ao descer ↓" value={t.rt_desce} min={0.01} max={2.2} step={0.01} decimals={2} unit="mm" disabled={t.modo === "normal"} mixed={mixed((x) => x.rt_desce)} color="var(--cyan)"
            onchange={(x) => patch(link ? { rt_desce: x, rt_sobe: x } : { rt_desce: x })} />
          <Slider label="Sensibilidade ao subir ↑" value={t.rt_sobe} min={0.01} max={2.2} step={0.01} decimals={2} unit="mm" disabled={t.modo === "normal"} mixed={mixed((x) => x.rt_sobe)} color="var(--ok)"
            onchange={(x) => patch(link ? { rt_desce: x, rt_sobe: x } : { rt_sobe: x })} />
        </div>

        <div class="col g10">
          <Slider label="Zona morta no topo" value={t.zm_press} min={0} max={0.5} step={0.01} decimals={2} unit="mm" mixed={mixed((x) => x.zm_press)} color="var(--warn)" onchange={(x) => patch({ zm_press: x })} />
          <Slider label="Zona morta no fundo" value={t.zm_solta} min={0} max={0.5} step={0.01} decimals={2} unit="mm" mixed={mixed((x) => x.zm_solta)} color="var(--warn)" onchange={(x) => patch({ zm_solta: x })} />
        </div>

        <div>
          <div class="label">Predefinições</div>
          <div class="presets">
            {#each PRESETS as p}
              <button class="preset" onclick={() => patch(p.patch)}><b>{p.name}</b><span class="tiny muted">{p.desc}</span></button>
            {/each}
          </div>
        </div>

        <div>
          <div class="label">Tipo de switch</div>
          <select class="full" value={mixed((x) => x.switch) ? "" : String(t.switch)} onchange={(e) => patch({ switch: Number((e.target as HTMLSelectElement).value) })}>
            {#if mixed((x) => x.switch)}<option value="">vários</option>{/if}
            {#each sw ?? [] as s, i}
              <option value={String(i)}>{s.nome} — curso {s.curso.toFixed(2)} mm</option>
            {/each}
          </select>
          <p class="tiny muted hint">Define o curso máximo usado nas contas. Só mude se trocou os switches.</p>
        </div>
      </div>
    {/if}
  </aside>
</div>

<style>
  .perf {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 400px;
    gap: 20px;
    align-items: start;
  }
  .left {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .kbwrap {
    margin-top: 14px;
  }
  .scale {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }
  .bar {
    width: 160px;
    height: 8px;
    border-radius: 4px;
    background: linear-gradient(to right, #2ed3e6, #60a5fa, #8b6cff, #d660dc);
  }
  .explain p + p {
    margin-top: 8px;
  }
  .insp {
    position: sticky;
    top: 0;
  }
  .nosel {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 50px 20px;
    color: var(--text-2);
  }
  .g14 {
    gap: 16px;
  }
  .g10 {
    gap: 10px;
  }
  .label {
    margin-bottom: 8px;
  }
  .hint {
    margin-top: 6px;
  }
  .rtbox {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 12px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .rtbox.off {
    opacity: 0.6;
  }
  .linkc {
    display: flex;
    gap: 6px;
    align-items: center;
    cursor: pointer;
  }
  .presets {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .preset {
    display: flex;
    flex-direction: column;
    gap: 2px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--panel-2);
    border: 1px solid var(--line);
    cursor: pointer;
  }
  .preset:hover {
    border-color: var(--accent);
  }
  select.full {
    width: 100%;
  }
</style>
