<script lang="ts">
  // Foto do mouse (ou o desenho próprio, se as fotos oficiais não foram baixadas) com
  // um ponto em cima de cada botão. Clicar no ponto escolhe o botão.
  import { fotoMouse } from "../lib/fotos";

  let {
    eid = null,
    selecionado = null,
    rotulos = [],
    onpick,
  }: {
    eid?: number | null;
    selecionado?: number | null;
    rotulos?: string[];
    onpick?: (botao: number) => void;
  } = $props();

  // posição de cada botão na foto (382 × 712), em %. Ordem: 0 esquerdo, 1 direito,
  // 2 roda, 3 avançar (lateral da frente), 4 voltar (lateral de trás)
  const PONTOS: [number, number][] = [
    [25, 15.5],
    [75, 15.5],
    [50, 19.6],
    [3.6, 37.4],
    [3.6, 50.2],
  ];

  let foto = $state<string | null>(null);
  $effect(() => {
    fotoMouse(eid).then((u) => (foto = u));
  });
</script>

<div class="stage">
  <div class="mouse">
    {#if foto}
      <img src={foto} alt="Beast Max visto de cima" draggable="false" />
    {:else}
      <svg viewBox="0 0 382 712" aria-label="Beast Max visto de cima (desenho)">
        <g fill="none" stroke="currentColor" stroke-linejoin="round">
          <path
            d="M70 70 C80 20 140 6 191 6 C242 6 302 20 312 70 L346 420 C356 600 290 704 191 704 C92 704 26 600 36 420 Z"
            stroke-width="3"
          />
          <path d="M191 6 L191 236" stroke-width="2" />
          <rect x="174" y="92" width="34" height="96" rx="17" stroke-width="2.5" />
          <path d="M44 320 Q191 250 338 320" stroke-width="2" />
          <path d="M60 236 L191 340 L322 236 M40 420 L191 520 L342 420 M191 340 L191 520 M110 640 L191 520 L272 640" stroke-width="1.5" opacity=".55" />
          <rect x="22" y="230" width="16" height="74" rx="6" stroke-width="2" />
          <rect x="22" y="316" width="16" height="80" rx="6" stroke-width="2" />
        </g>
      </svg>
    {/if}
    {#if onpick}
      {#each PONTOS as [x, y], i}
        <button
          class="ponto"
          class:sel={selecionado === i}
          class:lado={i >= 3}
          style:left="{x}%"
          style:top="{y}%"
          aria-label={rotulos[i] ?? `Botão ${i + 1}`}
          title={rotulos[i]}
          onclick={() => onpick(i)}
        >
          <span>{i + 1}</span>
        </button>
      {/each}
    {/if}
  </div>
</div>

<style>
  .stage {
    height: 100%;
    display: grid;
    place-items: center;
    padding: 28px 24px;
  }
  .mouse {
    position: relative;
    height: min(100%, 560px);
    aspect-ratio: 382 / 712;
    color: var(--ink-2);
  }
  img,
  svg {
    width: 100%;
    height: 100%;
    display: block;
    pointer-events: none;
  }
  .ponto {
    position: absolute;
    transform: translate(-50%, -50%);
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1.5px solid #f8f7f3;
    background: rgba(21, 21, 20, 0.72);
    color: #f8f7f3;
    font-family: var(--mono);
    font-size: 11.5px;
    font-weight: 600;
    display: grid;
    place-items: center;
    padding: 0;
    transition: transform 0.12s ease;
  }
  .ponto.lado {
    transform: translate(-80%, -50%);
  }
  .ponto:hover {
    transform: translate(-50%, -50%) scale(1.12);
  }
  .ponto.lado:hover {
    transform: translate(-80%, -50%) scale(1.12);
  }
  .ponto.sel {
    background: var(--signal);
    color: var(--on-signal);
    border-color: var(--on-signal);
  }
</style>
