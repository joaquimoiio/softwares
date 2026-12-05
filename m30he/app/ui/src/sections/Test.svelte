<script lang="ts">
  import { onMount } from "svelte";
  import { Activity, Crosshair, RotateCcw, Keyboard as KbIcon } from "@lucide/svelte";
  import Keyboard from "../components/Keyboard.svelte";
  import Modal from "../components/Modal.svelte";
  import { app, live, select } from "../lib/state.svelte";
  import { hidFromCode, hidLabel } from "../lib/hid";
  import { maxTravel } from "../lib/util";

  const av = $derived(app.views[app.ativo] ?? app.views[app.editando]!);
  const sw = $derived(app.catalogo?.switches);
  let calibrating = $state(false);
  let confirmCal = $state(false);
  let canvas: HTMLCanvasElement | undefined = $state();
  let pcKeys = $state<{ id: number; label: string; t: string }[]>([]);
  let held = $state<string[]>([]);
  let pid = 0;

  const focus = $derived(app.sel[0] ?? 9);

  onMount(() => {
    app.peak = app.peak.map(() => 0);
    live("profundidade", true);
    let raf = 0;
    const buf: { t: number; d: number }[] = [];
    let lastKey = -1;
    const draw = () => {
      raf = requestAnimationFrame(draw);
      if (!canvas) return;
      const k = focus;
      if (k !== lastKey) {
        buf.length = 0;
        lastKey = k;
      }
      const now = performance.now();
      buf.push({ t: now, d: app.depth[k] });
      while (buf.length && now - buf[0].t > 4000) buf.shift();
      const ctx = canvas.getContext("2d")!;
      const W = (canvas.width = canvas.clientWidth * devicePixelRatio);
      const H = (canvas.height = canvas.clientHeight * devicePixelRatio);
      ctx.clearRect(0, 0, W, H);
      const tr = av.teclas[k].curso;
      const max = maxTravel(tr, sw);
      const y = (d: number) => 10 * devicePixelRatio + (d / max) * (H - 20 * devicePixelRatio);
      ctx.strokeStyle = "#262c3a";
      ctx.lineWidth = 1;
      for (let m = 0; m <= max; m += 0.5) {
        ctx.beginPath();
        ctx.moveTo(0, y(m));
        ctx.lineTo(W, y(m));
        ctx.stroke();
      }
      ctx.strokeStyle = "#ffc24b";
      ctx.setLineDash([6, 4]);
      ctx.beginPath();
      ctx.moveTo(0, y(tr.acionamento));
      ctx.lineTo(W, y(tr.acionamento));
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.strokeStyle = "#2ed3e6";
      ctx.lineWidth = 2.5 * devicePixelRatio;
      ctx.beginPath();
      buf.forEach((p, i) => {
        const x = W - ((now - p.t) / 4000) * W;
        i ? ctx.lineTo(x, y(p.d)) : ctx.moveTo(x, y(p.d));
      });
      ctx.stroke();
      ctx.fillStyle = "#7a8396";
      ctx.font = `${11 * devicePixelRatio}px Inter Variable`;
      ctx.fillText(`acionamento ${tr.acionamento.toFixed(2)} mm`, 8 * devicePixelRatio, y(tr.acionamento) - 5 * devicePixelRatio);
    };
    raf = requestAnimationFrame(draw);

    const kd = (e: KeyboardEvent) => {
      const u = hidFromCode(e.code);
      const label = u !== null ? hidLabel(u) : e.code;
      if (e.type === "keydown") {
        if (!e.repeat) pcKeys = [{ id: pid++, label, t: new Date().toLocaleTimeString("pt-BR") }, ...pcKeys].slice(0, 18);
        if (!held.includes(label)) held = [...held, label];
        if (e.code === "Tab" || e.code.startsWith("Alt") || e.code === "Space") e.preventDefault();
      } else held = held.filter((x) => x !== label);
    };
    window.addEventListener("keydown", kd);
    window.addEventListener("keyup", kd);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("keydown", kd);
      window.removeEventListener("keyup", kd);
      live("profundidade", false);
      if (calibrating) live("calibracao", false);
    };
  });

  function deco(i: number) {
    const k = av.teclas[i];
    const max = maxTravel(k.curso, sw);
    const d = app.depth[i];
    const pressed = d >= k.curso.acionamento;
    const c = app.calib[i];
    let fill = pressed ? "#3b2f73" : "#252a36";
    if (calibrating) fill = c === 255 ? "#1f5f45" : c > 0 ? "#6b5520" : "#252a36";
    return {
      fill,
      label: k.nome,
      sub: d > 0.005 ? d.toFixed(2) : "",
      depth: d / max,
      peak: app.peak[i] / max,
      marker: k.curso.acionamento / max,
      outline: pressed ? "var(--accent-2)" : undefined,
    };
  }

  async function startCal() {
    confirmCal = false;
    app.calib = app.calib.map(() => 0);
    calibrating = true;
    await live("calibracao", true);
  }
  async function endCal() {
    calibrating = false;
    await live("calibracao", false);
  }
  const doneCount = $derived(app.calib.filter((c) => c === 255).length);
</script>

<div class="ts">
  <div class="left">
    <div class="card">
      <div class="card-title">
        <span class="icon"><Activity size={18} /></span>
        <h2>Profundidade de cada tecla, ao vivo</h2>
        <button class="btn sm" onclick={() => (app.peak = app.peak.map(() => 0))}><RotateCcw size={14} /> Zerar picos</button>
      </div>
      <Keyboard {deco} maxHeight="500px" onkeyclick={(i) => select([i])} compact />
      <div class="legend tiny muted">
        <span><i class="lg"></i> quanto a tecla desceu</span>
        <span><i class="ly"></i> ponto de acionamento</span>
        <span><i class="lp"></i> pico</span>
        <span>tecla roxa = acionada</span>
      </div>
      {#if app.editando !== app.ativo}
        <p class="tiny muted center">Mostrando os acionamentos do perfil ativo ({app.ativo + 1}).</p>
      {/if}
    </div>

    <div class="card">
      <div class="card-title"><span class="icon"><Crosshair size={18} /></span><h3>Calibração</h3>
        {#if calibrating}<span class="chip warn">{doneCount}/29 prontas</span>{/if}
      </div>
      {#if calibrating}
        <p class="small">Aperte <b>cada tecla devagar até o fundo</b> e solte. Amarelo = em andamento, verde = calibrada. Quando todas estiverem verdes, conclua.</p>
        <div class="row mt"><button class="btn primary" onclick={endCal}>Concluir calibração</button></div>
      {:else}
        <p class="small dim">Recalibra os sensores magnéticos. Faça se alguma tecla aciona fora do ponto, depois de trocar switches ou se a profundidade aqui parecer errada.</p>
        <div class="row mt"><button class="btn" onclick={() => (confirmCal = true)}>Iniciar calibração</button></div>
      {/if}
    </div>
  </div>

  <aside class="col right">
    <div class="card">
      <div class="card-title"><h3>Tecla {av.teclas[focus].nome}</h3><span class="tiny muted">clique em outra tecla para trocar</span></div>
      <div class="big num">{app.depth[focus].toFixed(2)} <span class="muted small">mm</span></div>
      <div class="tiny muted">pico {app.peak[focus].toFixed(2)} mm · aciona em {av.teclas[focus].curso.acionamento.toFixed(2)} mm</div>
      <canvas bind:this={canvas} class="graph"></canvas>
      <div class="tiny muted">últimos 4 segundos</div>
    </div>
    <div class="card">
      <div class="card-title"><span class="icon"><KbIcon size={18} /></span><h3>O que o computador recebe</h3></div>
      <div class="held">
        {#each held as h}<span class="kbd">{h}</span>{:else}<span class="tiny muted">nenhuma tecla segurada</span>{/each}
      </div>
      <div class="log">
        {#each pcKeys as k (k.id)}
          <div class="row small"><span class="kbd">{k.label}</span><span class="grow"></span><span class="tiny muted">{k.t}</span></div>
        {/each}
      </div>
    </div>
  </aside>
</div>

{#if confirmCal}
  <Modal title="Calibrar as teclas?" onclose={() => (confirmCal = false)}>
    <p class="small">O teclado entra em modo de calibração. Você vai apertar cada uma das 29 teclas até o fundo, devagar. Não aperte <span class="kbd">Fn</span> + outras teclas durante o processo.</p>
    {#snippet footer()}
      <button class="btn" onclick={() => (confirmCal = false)}>Cancelar</button>
      <button class="btn primary" onclick={startCal}>Começar</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .ts {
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
  .legend i {
    display: inline-block;
    width: 14px;
    height: 8px;
    border-radius: 2px;
    margin-right: 5px;
  }
  .lg {
    background: linear-gradient(90deg, #2ed3e6, #8b6cff);
  }
  .ly {
    background: var(--warn);
    height: 3px !important;
  }
  .lp {
    border-top: 2px dashed #fff8;
    height: 0 !important;
  }
  .center {
    text-align: center;
    margin-top: 6px;
  }
  .mt {
    margin-top: 12px;
  }
  .big {
    font-size: 38px;
    font-weight: 750;
    letter-spacing: -0.02em;
  }
  .graph {
    width: 100%;
    height: 200px;
    margin: 12px 0 4px;
    background: var(--bg-2);
    border-radius: 10px;
  }
  .held {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    min-height: 26px;
    margin-bottom: 10px;
  }
  .log {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 260px;
    overflow: auto;
  }
</style>
