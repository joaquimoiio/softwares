import type { Estagio, Ligacao } from "./types";

export const NOMES_LIGACAO: Record<Ligacao, string> = {
  receptor_8k: "sem fio · receptor 4K/8K",
  receptor_1k: "sem fio · receptor 1K",
  cabo: "no cabo",
  outro: "USB",
};

export function fmtDpi(e: Estagio): string {
  return e.x === e.y ? String(e.x) : `${e.x}×${e.y}`;
}

export function fmtNum(v: number, casas = 0): string {
  return v.toLocaleString("pt-BR", { minimumFractionDigits: casas, maximumFractionDigits: casas });
}

export function fmtHz(hz: number): string {
  return hz >= 1000 ? `${hz / 1000}K` : String(hz);
}

export function clamp(v: number, a: number, b: number) {
  return Math.min(b, Math.max(a, v));
}
