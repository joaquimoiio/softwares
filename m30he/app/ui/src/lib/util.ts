import type { KeyView, ProfileView, Trigger } from "./types";

export const MODE_NAME: Record<string, string> = { normal: "Normal", rt: "Rapid Trigger", rt_continuo: "RT contínuo" };
export const LAYER_NAME = ["Camada 0 · normal", "Camada 1 · Fn", "Camada 2", "Camada 3 · Fn (alt.)"];

export function mm(v: number) {
  return v.toFixed(2);
}

export function maxTravel(t: Trigger, switches: { curso: number }[] | undefined) {
  return switches?.[t.switch]?.curso ?? 3.4;
}

export function trigDesc(t: Trigger) {
  let s = `${MODE_NAME[t.modo]} · ${mm(t.acionamento)} mm`;
  if (t.modo !== "normal") s += ` · RT ${mm(t.rt_desce)}/${mm(t.rt_sobe)}`;
  if (t.zm_press || t.zm_solta) s += ` · ZM ${mm(t.zm_press)}/${mm(t.zm_solta)}`;
  return s;
}

export function trigGroups(v: ProfileView) {
  const g = new Map<string, { desc: string; t: Trigger; keys: number[] }>();
  for (const k of v.teclas) {
    const d = trigDesc(k.curso);
    if (!g.has(d)) g.set(d, { desc: d, t: k.curso, keys: [] });
    g.get(d)!.keys.push(k.i);
  }
  return [...g.values()].sort((a, b) => b.keys.length - a.keys.length);
}

export function isRemapped(k: KeyView, layer: number) {
  const f = k.fabrica[layer];
  return !!f && f.code.join() !== k.mapa[layer].code.join();
}

/** Cor do mapa de calor do acionamento: curto = ciano, fundo = violeta/rosa. */
export function heat(frac: number) {
  const t = Math.min(1, Math.max(0, frac));
  const stops = [
    [46, 211, 230],
    [96, 165, 250],
    [139, 108, 255],
    [214, 96, 220],
  ];
  const x = t * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(x));
  const f = x - i;
  const c = stops[i].map((a, j) => Math.round(a + (stops[i + 1][j] - a) * f));
  // escurece para servir de fundo da tecla
  return "#" + c.map((v) => Math.round(v * 0.55 + 18).toString(16).padStart(2, "0")).join("");
}

export function tint(hex: string, amount = 0.35) {
  if (!hex?.startsWith("#") || hex.length < 7) return "#272d3b";
  const base = [0x1c, 0x21, 0x2c];
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return "#" + c.map((v, j) => Math.round(base[j] + (v - base[j]) * amount).toString(16).padStart(2, "0")).join("");
}

export function keyName(v: ProfileView | null, i: number) {
  return v?.teclas[i]?.nome ?? `#${i}`;
}

export function names(v: ProfileView | null, keys: number[]) {
  return keys.map((k) => keyName(v, k)).join(", ");
}

export function same<T>(arr: T[], f: (x: T) => unknown): boolean {
  if (!arr.length) return true;
  const a = JSON.stringify(f(arr[0]));
  return arr.every((x) => JSON.stringify(f(x)) === a);
}

export function hslHex(h: number, s = 1, l = 0.5) {
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return "#" + [f(0), f(8), f(4)].map((x) => x.toString(16).padStart(2, "0")).join("");
}
