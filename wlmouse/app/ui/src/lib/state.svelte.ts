// Estado global da interface (runes do Svelte 5).
import { call, ouvir } from "./api";
import type { Bateria, Catalogo, Edicao, EstadoMouse, Evento, Info, ItemHistorico, Perfil, Receptor } from "./types";

export type Secao = "botoes" | "dpi" | "desempenho" | "macros" | "receptor" | "perfis" | "teste";

export interface Aviso {
  id: number;
  tipo: "ok" | "erro" | "info";
  texto: string;
  detalhe?: string;
}

export const app = $state({
  conectado: false,
  mouse: "procurando" as EstadoMouse,
  info: null as Info | null,
  erro: null as string | null,
  ativo: 0,
  editando: 0,
  secao: "botoes" as Secao,
  botao: 0,
  perfis: [] as (Perfil | null)[],
  receptor: null as Receptor | null,
  bateria: null as Bateria | null,
  catalogo: null as Catalogo | null,
  hist: { desfazer: [] as ItemHistorico[], refazer: [] as ItemHistorico[] },
  avisos: [] as Aviso[],
  ocupado: false,
  tema: (localStorage.getItem("wlmouse.tema") ?? "claro") as "claro" | "escuro",
  /** nomes dos perfis, gravados no próprio mouse */
  nomes: [] as string[],
  /** um campo está capturando teclas (atalhos do app ficam quietos) */
  capturando: false,
  // teste ao vivo
  teste: { ligado: false, hz: 0, pico: 0, botoes: 0, cliques: [] as { botao: number; ms: number; duplo: boolean; t: number }[] },
});

export function perfil(): Perfil | null {
  return app.perfis[app.editando] ?? null;
}

export function nomePerfil(i: number): string {
  const n = app.nomes[i]?.trim() ?? "";
  // "Profile N" é o nome que o mouse usa quando não tem nome
  return !n || /^Profile \d$/.test(n) ? `Perfil ${i + 1}` : n;
}

export async function gravarNome(p: number, nome: string) {
  const r = await acao<string>("nome_perfil", { perfil: p, nome: nome.trim() }, "Nome gravado no mouse");
  if (r !== null) app.nomes[p] = r;
}

export function trocarTema() {
  app.tema = app.tema === "claro" ? "escuro" : "claro";
  localStorage.setItem("wlmouse.tema", app.tema);
  document.documentElement.dataset.tema = app.tema;
}

let avisoId = 1;
export function avisar(tipo: Aviso["tipo"], texto: string, detalhe?: string, ms = 3600) {
  const a = { id: avisoId++, tipo, texto, detalhe };
  app.avisos = [...app.avisos.slice(-2), a];
  setTimeout(() => (app.avisos = app.avisos.filter((x) => x.id !== a.id)), ms);
}

async function carregarPerfil(p: number) {
  try {
    app.perfis[p] = await call<Perfil>("perfil", { perfil: p });
  } catch {
    /* mouse dormindo: fica o que já tinha */
  }
}

async function carregarTudo() {
  const n = app.info?.perfis ?? 1;
  if (app.perfis.length !== n) app.perfis = Array(n).fill(null);
  if (app.editando >= n) app.editando = 0;
  await carregarPerfil(app.editando);
  for (let p = 0; p < n; p++) if (p !== app.editando) await carregarPerfil(p);
  try {
    app.receptor = await call<Receptor | null>("receptor");
  } catch {
    app.receptor = null;
  }
  app.nomes = (await call<string[]>("nomes").catch(() => [])) ?? [];
}

const CLIQUE_DUPLO_MS = 80;
let ultimoClique: Record<number, number> = {};

function aoEvento(e: Evento) {
  switch (e.tipo) {
    case "status": {
      const antes = app.mouse;
      app.conectado = e.conectado;
      app.mouse = e.mouse;
      app.info = e.info;
      app.erro = e.erro;
      if (e.ativo !== null) app.ativo = e.ativo;
      if (e.mouse === "pronto" && antes !== "pronto") carregarTudo();
      break;
    }
    case "bateria":
      app.bateria = { nivel: e.nivel, carregando: e.carregando };
      break;
    case "perfil":
      carregarPerfil(e.perfil);
      break;
    case "ativo":
      if (e.perfil !== app.ativo) {
        app.ativo = e.perfil;
        avisar("info", `O mouse passou para o ${nomePerfil(e.perfil)}`);
      }
      break;
    case "historico":
      app.hist = { desfazer: e.desfazer, refazer: e.refazer };
      break;
    case "gravado":
      avisar("ok", e.desfeito ? `Desfeito: ${e.rotulo}` : e.rotulo, "gravado e conferido no mouse", 2200);
      break;
    case "movimento":
      app.teste.hz = e.hz;
      app.teste.pico = Math.max(app.teste.pico, e.hz);
      app.teste.botoes = e.botoes;
      break;
    case "clique": {
      app.teste.botoes = e.desceu ? app.teste.botoes | (1 << e.botao) : app.teste.botoes & ~(1 << e.botao);
      if (e.desceu) {
        const ant = ultimoClique[e.botao];
        const dt = ant === undefined ? Infinity : e.ms - ant;
        ultimoClique[e.botao] = e.ms;
        app.teste.cliques = [{ botao: e.botao, ms: dt, duplo: dt < CLIQUE_DUPLO_MS, t: e.ms }, ...app.teste.cliques].slice(0, 40);
      }
      break;
    }
    case "aviso":
      avisar("info", e.msg);
      break;
  }
}

export async function iniciar() {
  document.documentElement.dataset.tema = app.tema;
  await ouvir(aoEvento);
  app.catalogo = await call<Catalogo>("catalogo");
  const st = await call<Extract<Evento, { tipo: "status" }>>("estado");
  aoEvento(st);
  if (st.mouse === "pronto") await carregarTudo();
  const b = await call<Bateria | null>("bateria").catch(() => null);
  if (b) app.bateria = b;
}

/** Grava uma mudança no perfil em edição. A resposta já vem conferida. */
export async function editar(e: Edicao, perfil = app.editando) {
  app.ocupado = true;
  try {
    app.perfis[perfil] = await call<Perfil>("editar", { perfil, edicao: e });
  } catch (err) {
    avisar("erro", "Não deu para gravar", String(err), 6000);
    await carregarPerfil(perfil);
  } finally {
    app.ocupado = false;
  }
}

export async function acao<T = unknown>(cmd: string, args: Record<string, unknown> = {}, ok?: string): Promise<T | null> {
  app.ocupado = true;
  try {
    const r = await call<T>(cmd, args);
    if (ok) avisar("ok", ok);
    return r;
  } catch (err) {
    avisar("erro", "Não deu certo", String(err), 6000);
    return null;
  } finally {
    app.ocupado = false;
  }
}

export async function desfazer() {
  if (app.hist.desfazer.length) await acao("desfazer");
}
export async function refazer() {
  if (app.hist.refazer.length) await acao("refazer");
}

export async function ativarPerfil(p: number) {
  const r = await acao("ativar_perfil", { perfil: p });
  if (r !== null) app.ativo = p;
}
