// Estado global da interface (runes do Svelte 5).
import { call, onDeviceEvent } from "./api";
import type { Catalog, DevEvent, Edit, HistItem, Info, ProfileView } from "./types";

export type Section = "geral" | "desempenho" | "avancadas" | "mapa" | "luz" | "macros" | "teste" | "perfis" | "config";

export interface Toast {
  id: number;
  kind: "ok" | "erro" | "info" | "desfeito";
  text: string;
  detail?: string;
}

export const NUM_KEYS = 29;

export const app = $state({
  conectado: false,
  carregando: true,
  caminho: null as string | null,
  info: null as Info | null,
  erro: null as string | null,
  ativo: 0,
  editando: 0,
  secao: "geral" as Section,
  views: [null, null, null] as (ProfileView | null)[],
  catalogo: null as Catalog | null,
  sel: [] as number[],
  hist: { desfazer: [] as HistItem[], refazer: [] as HistItem[] },
  leds: [] as string[],
  depth: Array(NUM_KEYS).fill(0) as number[],
  peak: Array(NUM_KEYS).fill(0) as number[],
  calib: Array(NUM_KEYS).fill(-1) as number[],
  toasts: [] as Toast[],
  ocupado: false,
  nomes: JSON.parse(localStorage.getItem("m30he.nomes") ?? '["Perfil 1","Perfil 2","Perfil 3"]') as string[],
  nomesMacro: JSON.parse(localStorage.getItem("m30he.macros") ?? "[]") as string[],
});

export function view(): ProfileView | null {
  return app.views[app.editando];
}

export function saveNames() {
  localStorage.setItem("m30he.nomes", JSON.stringify(app.nomes));
  localStorage.setItem("m30he.macros", JSON.stringify(app.nomesMacro));
}

let toastId = 1;
export function toast(kind: Toast["kind"], text: string, detail?: string, ms = 3800) {
  const t = { id: toastId++, kind, text, detail };
  app.toasts = [...app.toasts.slice(-3), t];
  setTimeout(() => (app.toasts = app.toasts.filter((x) => x.id !== t.id)), ms);
}

async function loadProfile(p: number) {
  try {
    app.views[p] = await call<ProfileView>("perfil", { perfil: p });
  } catch (e) {
    /* desconectado */
  }
}

function onEvent(e: DevEvent) {
  switch (e.tipo) {
    case "status":
      app.conectado = e.conectado;
      app.carregando = e.carregando;
      app.caminho = e.caminho;
      app.info = e.info;
      app.erro = e.erro;
      if (e.ativo !== null && e.ativo !== undefined) app.ativo = e.ativo;
      break;
    case "perfil":
      loadProfile(e.perfil);
      break;
    case "ativo":
      app.ativo = e.perfil;
      toast("info", `Perfil ${e.perfil + 1} ativado no teclado`);
      break;
    case "historico":
      app.hist = { desfazer: e.desfazer, refazer: e.refazer };
      break;
    case "gravado":
      if (e.desfeito) toast("desfeito", `Desfeito: ${e.rotulo}`);
      else if (e.bytes === 0) toast("info", `Sem mudança: ${e.rotulo}`, "já estava assim no teclado", 2200);
      else toast("ok", `Gravado e conferido — ${e.rotulo}`, `perfil ${e.perfil + 1} · ${e.bytes} byte(s)`);
      break;
    case "leds":
      app.leds = e.cores;
      break;
    case "profundidade":
      for (const [k, d] of e.teclas) {
        app.depth[k] = d;
        if (d > app.peak[k]) app.peak[k] = d;
      }
      break;
    case "calibracao":
      for (const [k, s] of e.teclas) app.calib[k] = s;
      break;
    case "aviso":
      toast("info", e.msg, undefined, 6000);
      break;
  }
}

export async function init() {
  await onDeviceEvent(onEvent);
  app.catalogo = await call<Catalog>("catalogo");
  const st = await call<any>("estado");
  app.conectado = st.conectado;
  app.ativo = st.ativo ?? 0;
  app.editando = app.ativo < 3 ? app.ativo : 0;
  app.info = st.info;
  app.caminho = st.caminho;
  app.erro = st.erro;
  await Promise.all([0, 1, 2].map(loadProfile));
  app.carregando = false;
  call("historico");
}

/** Grava uma edição no perfil sendo editado. Devolve true se deu certo. */
export async function edit(e: Edit, perfil = app.editando): Promise<boolean> {
  app.ocupado = true;
  try {
    await call("editar", { perfil, edicao: e });
    return true;
  } catch (err) {
    toast("erro", "Não gravou", String(err), 7000);
    return false;
  } finally {
    app.ocupado = false;
  }
}

export async function undo() {
  try {
    await call("desfazer");
  } catch (err) {
    toast("info", String(err), undefined, 2000);
  }
}

export async function redo() {
  try {
    await call("refazer");
  } catch (err) {
    toast("info", String(err), undefined, 2000);
  }
}

export async function live(tipo: "leds" | "profundidade" | "calibracao", ligado: boolean) {
  try {
    await call("ao_vivo", { tipo, ligado });
  } catch (err) {
    toast("erro", "Modo ao vivo falhou", String(err));
  }
}

// ------------------------------------------------------------------ seleção
export function select(keys: number[], mode: "set" | "add" | "toggle" = "set") {
  if (mode === "set") app.sel = [...new Set(keys)].sort((a, b) => a - b);
  else if (mode === "add") app.sel = [...new Set([...app.sel, ...keys])].sort((a, b) => a - b);
  else {
    const s = new Set(app.sel);
    for (const k of keys) s.has(k) ? s.delete(k) : s.add(k);
    app.sel = [...s].sort((a, b) => a - b);
  }
}

export const WASD = [9, 14, 15, 16];
