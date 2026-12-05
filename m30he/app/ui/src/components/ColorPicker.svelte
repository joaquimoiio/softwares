<script lang="ts">
  interface Props {
    value: string;
    /** chamado ao soltar / escolher (grava) */
    onchange: (hex: string) => void;
    oninput?: (hex: string) => void;
  }
  let { value, onchange, oninput }: Props = $props();

  const SWATCHES = ["#ffffff", "#ff0000", "#ff6a00", "#ffd000", "#5dff00", "#00ff9d", "#00e1ff", "#0066ff", "#6a00ff", "#d400ff", "#ff0090", "#000000"];

  function hexToHsv(hex: string): [number, number, number] {
    const n = parseInt(hex.slice(1), 16);
    const r = ((n >> 16) & 255) / 255,
      g = ((n >> 8) & 255) / 255,
      b = (n & 255) / 255;
    const mx = Math.max(r, g, b),
      mn = Math.min(r, g, b),
      d = mx - mn;
    let h = 0;
    if (d) {
      if (mx === r) h = ((g - b) / d) % 6;
      else if (mx === g) h = (b - r) / d + 2;
      else h = (r - g) / d + 4;
      h *= 60;
      if (h < 0) h += 360;
    }
    return [h, mx ? d / mx : 0, mx];
  }
  function hsvToHex(h: number, s: number, v: number): string {
    const f = (n: number) => {
      const k = (n + h / 60) % 6;
      return Math.round((v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255);
    };
    return "#" + [f(5), f(3), f(1)].map((x) => x.toString(16).padStart(2, "0")).join("");
  }

  let hsv = $state<[number, number, number]>([0, 0, 1]);
  let dragging = $state(false);
  let hexText = $state("");
  $effect(() => {
    if (!dragging && /^#[0-9a-f]{6}$/i.test(value)) {
      const cur = hsvToHex(...hsv);
      if (cur.toLowerCase() !== value.toLowerCase()) hsv = hexToHsv(value);
      hexText = value;
    }
  });
  const current = $derived(hsvToHex(...hsv));
  let recent = $state<string[]>(JSON.parse(localStorage.getItem("m30he.cores") ?? "[]"));

  function remember(c: string) {
    recent = [c, ...recent.filter((x) => x !== c)].slice(0, 8);
    localStorage.setItem("m30he.cores", JSON.stringify(recent));
  }

  function finish() {
    dragging = false;
    hexText = current;
    remember(current);
    onchange(current);
  }

  function svPointer(e: PointerEvent, el: HTMLElement) {
    const r = el.getBoundingClientRect();
    const s = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
    const v = 1 - Math.min(1, Math.max(0, (e.clientY - r.top) / r.height));
    hsv = [hsv[0], s, v];
    oninput?.(current);
  }
  function huePointer(e: PointerEvent, el: HTMLElement) {
    const r = el.getBoundingClientRect();
    hsv = [Math.min(359.9, Math.max(0, ((e.clientX - r.left) / r.width) * 360)), hsv[1] || 1, hsv[2] || 1];
    oninput?.(current);
  }

  function drag(handler: (e: PointerEvent, el: HTMLElement) => void) {
    return (e: PointerEvent) => {
      const el = e.currentTarget as HTMLElement;
      dragging = true;
      el.setPointerCapture(e.pointerId);
      handler(e, el);
      const mv = (ev: PointerEvent) => handler(ev, el);
      const up = () => {
        el.removeEventListener("pointermove", mv);
        el.removeEventListener("pointerup", up);
        finish();
      };
      el.addEventListener("pointermove", mv);
      el.addEventListener("pointerup", up);
    };
  }

  function pick(c: string) {
    hsv = hexToHsv(c);
    hexText = c;
    remember(c);
    onchange(c);
  }
</script>

<div class="cp">
  <div class="sv" style="background-color: hsl({hsv[0]} 100% 50%)" onpointerdown={drag(svPointer)} role="slider" aria-valuenow={hsv[1]} tabindex="-1">
    <div class="white"></div>
    <div class="black"></div>
    <div class="dot" style="left:{hsv[1] * 100}%; top:{(1 - hsv[2]) * 100}%; background:{current}"></div>
  </div>
  <div class="hue" onpointerdown={drag(huePointer)} role="slider" aria-valuenow={hsv[0]} tabindex="-1">
    <div class="hdot" style="left:{(hsv[0] / 360) * 100}%"></div>
  </div>
  <div class="row">
    <div class="preview" style="background:{current}"></div>
    <input
      type="text"
      class="mono grow"
      value={hexText}
      oninput={(e) => (hexText = (e.target as HTMLInputElement).value)}
      onkeydown={(e) => {
        if (e.key === "Enter") {
          const v = hexText.startsWith("#") ? hexText : "#" + hexText;
          if (/^#[0-9a-f]{6}$/i.test(v)) pick(v.toLowerCase());
        }
      }}
    />
  </div>
  <div class="sw">
    {#each SWATCHES as c}
      <button class="s" style="background:{c}" title={c} onclick={() => pick(c)} aria-label={c}></button>
    {/each}
  </div>
  {#if recent.length}
    <div class="tiny muted">Recentes</div>
    <div class="sw">
      {#each recent as c}
        <button class="s" style="background:{c}" title={c} onclick={() => pick(c)} aria-label={c}></button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .cp {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .sv {
    position: relative;
    height: 150px;
    border-radius: 10px;
    cursor: crosshair;
    overflow: hidden;
  }
  .white {
    position: absolute;
    inset: 0;
    background: linear-gradient(to right, #fff, rgba(255, 255, 255, 0));
  }
  .black {
    position: absolute;
    inset: 0;
    background: linear-gradient(to top, #000, rgba(0, 0, 0, 0));
  }
  .dot {
    position: absolute;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2.5px solid #fff;
    transform: translate(-50%, -50%);
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.4), 0 2px 6px rgba(0, 0, 0, 0.5);
    pointer-events: none;
  }
  .hue {
    position: relative;
    height: 14px;
    border-radius: 7px;
    background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
    cursor: pointer;
  }
  .hdot {
    position: absolute;
    top: 50%;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 3px solid #fff;
    transform: translate(-50%, -50%);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.5);
    pointer-events: none;
  }
  .preview {
    width: 36px;
    height: 36px;
    border-radius: 9px;
    border: 1px solid var(--line-2);
  }
  .sw {
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 6px;
  }
  .s {
    aspect-ratio: 1;
    border-radius: 7px;
    border: 1px solid rgba(255, 255, 255, 0.15);
    cursor: pointer;
    padding: 0;
  }
  .s:hover {
    transform: scale(1.1);
  }
</style>
