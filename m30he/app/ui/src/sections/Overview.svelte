<script lang="ts">
  import { onMount } from "svelte";
  import { Lightbulb, Gauge, Keyboard as KbIcon, Sparkles, TriangleAlert, ArrowRight, Radio } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import { app, edit, live, select } from "../lib/state.svelte";
  import { trigGroups, isRemapped, tint, names, LAYER_NAME } from "../lib/util";

  const v = $derived(app.views[app.editando]!);
  const groups = $derived(trigGroups(v));
  const remaps = $derived(
    [0, 1, 2, 3].flatMap((l) => v.teclas.filter((k) => isRemapped(k, l)).map((k) => ({ l, k })))
  );
  const dangers = $derived([0, 1, 2, 3].flatMap((l) => v.teclas.filter((k) => k.mapa[l].perigo).map((k) => ({ l, k }))));
  const isActive = $derived(app.editando === app.ativo);
  const macrosUsed = $derived(v.macros.filter((m) => m.length).length);

  onMount(() => {
    live("leds", true);
    return () => live("leds", false);
  });

  const showLive = $derived(isActive && app.leds.length >= 29);

  function deco(i: number) {
    const k = v.teclas[i];
    const c = showLive ? app.leds[i] : v.luz.efeito === 0 ? k.cor : v.luz.cor_unica ? v.luz.cor : k.cor;
    const off = c === "#000000";
    return {
      fill: off ? "#232834" : tint(c, 0.32),
      glow: off ? undefined : c,
      label: k.mapa[0].rotulo,
      sub: k.curso.modo !== "normal" ? `${k.curso.acionamento.toFixed(2)}` : undefined,
      badge: k.curso.modo !== "normal" ? "RT" : undefined,
      dot: isRemapped(k, 0) ? "var(--accent-2)" : undefined,
    };
  }

  async function disableDanger() {
    for (const { l, k } of dangers) await edit({ op: "mapa", camada: l, teclas: [k.i], code: [16, 0, 0] });
  }
</script>

<div class="ov">
  <div class="left">
    <div class="card stage">
      <div class="card-title">
        <span class="icon"><Radio size={18} /></span>
        <h2>{showLive ? "LEDs agora, ao vivo" : "Configuração do perfil"}</h2>
        {#if showLive}<span class="chip cyan tiny">ao vivo</span>{:else}<span class="chip tiny">perfil {app.editando + 1} não está ativo — mostrando a configuração</span>{/if}
      </div>
      <Keyboard {deco} extraLeds={app.leds.length > 30 ? [app.leds[29], app.leds[30]] : ["#fe0000", "#fe0000"]} maxHeight="520px" compact />
      <div class="legend tiny muted">
        <span><span class="dotl" style="background:var(--accent-2)"></span> remapeada</span>
        <span><span class="b">RT</span> Rapid Trigger (número = acionamento em mm)</span>
        <span>faixa à esquerda = LEDs extras 29/30</span>
      </div>
    </div>

    {#if dangers.length}
      <div class="alert danger">
        <TriangleAlert size={20} />
        <div class="grow">
          <p><b>Atalho de reset de fábrica ativo:</b> {dangers.map(({ l, k }) => `${l === 0 ? "" : "Fn+"}${k.nome} (camada ${l})`).join(", ")}.</p>
          <p class="small">Encostar em <span class="kbd">Fn</span>+<span class="kbd">Tab</span> sem querer apaga todas as configurações — uma causa provável do “não salva / volta sozinho”.</p>
        </div>
        <button class="btn danger" onclick={disableDanger}>Desativar atalho</button>
      </div>
    {/if}
  </div>

  <div class="right">
    <button class="card sum" onclick={() => (app.secao = "luz")}>
      <div class="card-title"><span class="icon"><Lightbulb size={18} /></span><h3>Iluminação</h3><ArrowRight size={16} class="go" /></div>
      <div class="row">
        <div class="sw" style="background:{v.luz.cor_unica ? v.luz.cor : 'conic-gradient(red,yellow,lime,cyan,blue,magenta,red)'}"></div>
        <div class="col g2">
          <b>{v.luz.efeito_nome}</b>
          <span class="small muted">brilho {v.luz.brilho}% · velocidade {v.luz.velocidade} · {v.luz.cor_unica ? "cor única " + v.luz.cor : "multicor"}</span>
        </div>
      </div>
      {#if v.luz.brilho === 0}<div class="tiny warn-t">Brilho em 0%: as teclas ficam apagadas (só a faixa lateral acende).</div>{/if}
    </button>

    <button class="card sum" onclick={() => (app.secao = "desempenho")}>
      <div class="card-title"><span class="icon"><Gauge size={18} /></span><h3>Curso das teclas</h3><ArrowRight size={16} class="go" /></div>
      <div class="col g6">
        {#each groups.slice(0, 4) as g}
          <div class="grp" role="presentation" onclick={(e) => { e.stopPropagation(); select(g.keys); app.secao = "desempenho"; }}>
            <span class="chip" class:accent={g.t.modo !== "normal"}>{g.keys.length}</span>
            <span class="grow small"><b>{g.desc}</b><br /><span class="muted">{names(v, g.keys)}</span></span>
          </div>
        {/each}
      </div>
      <div class="small muted">Polling {v.desempenho.polling_hz} Hz · estabilidade {v.desempenho.estabilidade ? "ligada" : "desligada"}</div>
    </button>

    <button class="card sum" onclick={() => (app.secao = "mapa")}>
      <div class="card-title"><span class="icon"><KbIcon size={18} /></span><h3>Teclas remapeadas</h3><ArrowRight size={16} class="go" /></div>
      {#if remaps.length}
        <div class="row wrap g6">
          {#each remaps.slice(0, 14) as { l, k }}
            <span class="chip" class:danger={k.mapa[l].perigo}>{l ? "Fn" + (l > 1 ? l : "") + "+" : ""}{k.nome} → {k.mapa[l].rotulo}</span>
          {/each}
          {#if remaps.length > 14}<span class="chip">+{remaps.length - 14}</span>{/if}
        </div>
      {:else}
        <span class="small muted">Nenhuma — tudo como veio de fábrica.</span>
      {/if}
    </button>

    <button class="card sum" onclick={() => (app.secao = "avancadas")}>
      <div class="card-title"><span class="icon"><Sparkles size={18} /></span><h3>Avançadas e macros</h3><ArrowRight size={16} class="go" /></div>
      <span class="small muted">
        {v.avancadas.filter((b) => b.tipo !== "macro").length} tecla(s) avançada(s) · {macrosUsed} macro(s) gravada(s) · {v.avancadas.filter((b) => b.tipo === "macro").length} ligada(s) a teclas
      </span>
    </button>
  </div>
</div>

<style>
  .ov {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    gap: 20px;
    align-items: start;
  }
  .left,
  .right {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .legend {
    display: flex;
    gap: 18px;
    justify-content: center;
    margin-top: 10px;
  }
  .dotl {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-right: 4px;
  }
  .b {
    background: var(--accent);
    color: #fff;
    border-radius: 4px;
    padding: 0 4px;
    font-weight: 800;
    font-size: 9px;
  }
  .sum {
    text-align: left;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition: border-color 0.12s;
  }
  .sum:hover {
    border-color: var(--line-2);
  }
  .sum .card-title {
    margin-bottom: 0;
  }
  .sum :global(.go) {
    color: var(--muted);
  }
  .sw {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    border: 1px solid var(--line-2);
    flex-shrink: 0;
  }
  .g2 {
    gap: 2px;
  }
  .g6 {
    gap: 6px;
  }
  .grp {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 6px;
    border-radius: 8px;
  }
  .grp:hover {
    background: var(--panel-2);
  }
  .warn-t {
    color: var(--warn);
  }
</style>
