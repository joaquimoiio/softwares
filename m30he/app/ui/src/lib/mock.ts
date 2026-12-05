// Teclado simulado (só para abrir a interface fora do app, em revisão visual).
import data from "./mock-data.json";
import type { CatalogItem, Code, CodeView, DevEvent, HistItem, ProfileView } from "./types";

type Listener = (e: DevEvent) => void;
const listeners = new Set<Listener>();
const emit = (e: DevEvent) => setTimeout(() => listeners.forEach((l) => l(e)), 0);

let views: ProfileView[] = structuredClone(data.perfis as unknown as ProfileView[]);
const undo: { item: HistItem; before: ProfileView[] }[] = [];
const redo: { item: HistItem; before: ProfileView[] }[] = [];
let nextId = 1;
let liveLeds: number | null = null;
let liveDepth: number | null = null;
const catalog = data.catalogo.keycodes as unknown as CatalogItem[];

function codeView(c: Code): CodeView {
  const it = catalog.find((x) => x.code.join() === c.join());
  if (it) return { code: c, nome: it.name, rotulo: it.label, cat: it.cat, perigo: it.danger };
  const kinds: Record<number, string> = { 112: "Macro", 144: "DKS", 145: "TGL", 146: "MT", 147: "RS", 148: "SOCD", 149: "OKS" };
  if (kinds[c[0]]) return { code: c, nome: `raw:${c}`, rotulo: kinds[c[0]], cat: c[0] === 112 ? "macro" : "avancada", perigo: false };
  if (c[0] === 16 && c[1]) return { code: c, nome: "combo", rotulo: "Combo", cat: "combinacao", perigo: false };
  return { code: c, nome: `raw:${c}`, rotulo: c.join(","), cat: "outro", perigo: false };
}

function hist() {
  emit({ tipo: "historico", desfazer: undo.map((u) => u.item).reverse(), refazer: redo.map((u) => u.item).reverse() });
}

function applyEdit(p: number, e: any): string {
  const v = views[p];
  switch (e.op) {
    case "luz":
      Object.assign(v.luz, e.patch);
      if (e.patch.efeito !== undefined) v.luz.efeito_nome = data.catalogo.efeitos[e.patch.efeito];
      return "luz";
    case "desempenho":
      Object.assign(v.desempenho, e.patch);
      return "desempenho geral";
    case "curso":
      for (const k of e.teclas) Object.assign(v.teclas[k].curso, e.patch);
      return `curso: ${e.teclas.map((k: number) => v.teclas[k].nome).join(", ")}`;
    case "cores":
      for (const k of e.teclas) v.teclas[k].cor = e.cor;
      return `cor ${e.cor}`;
    case "cores_todas":
      e.cores.forEach((c: string, k: number) => (v.teclas[k].cor = c));
      return "cores por tecla";
    case "mapa":
      for (const k of e.teclas) v.teclas[k].mapa[e.camada] = codeView(e.code);
      return `camada ${e.camada}`;
    case "mapa_fabrica":
      for (const k of e.teclas)
        for (const l of e.camada === null ? [0, 1, 2, 3] : [e.camada]) v.teclas[k].mapa[l] = v.teclas[k].fabrica[l]!;
      return "mapa de fábrica";
    case "macro_salvar":
      v.macros[e.id] = e.acoes;
      return `macro M${e.id + 1}`;
    case "macro_ligar":
      v.teclas[e.tecla].mapa[e.camada] = codeView([112, e.id, e.modo]);
      v.avancadas.push({ tipo: "macro", camada: e.camada, tecla: e.tecla, id: e.id, modo: e.modo });
      return `M${e.id + 1}`;
    case "mt":
      v.teclas[e.tecla].mapa[e.camada] = codeView([146, 0, e.mt.tempo_ms / 10]);
      v.avancadas.push({ tipo: "mt", camada: e.camada, tecla: e.tecla, slot: 0, mt: e.mt });
      return "MT";
    case "dks":
      v.teclas[e.tecla].mapa[e.camada] = codeView([144, 0, 0]);
      v.avancadas.push({ tipo: "dks", camada: e.camada, tecla: e.tecla, slot: 0, dks: e.dks });
      return "DKS";
    case "par":
      v.teclas[e.a].mapa[e.camada] = codeView([147 + ["rs", "socd", "oks"].indexOf(e.modo), 0, e.b]);
      v.teclas[e.b].mapa[e.camada] = codeView([147 + ["rs", "socd", "oks"].indexOf(e.modo), 1, e.a]);
      v.avancadas.push({ tipo: "par", camada: e.camada, modo: e.modo, a: e.a, b: e.b, slot_a: 0, slot_b: 1 });
      return e.modo.toUpperCase();
    case "remover_avancada":
      v.avancadas = v.avancadas.filter((b: any) => !(b.camada === e.camada && (b.tecla === e.tecla || b.a === e.tecla || b.b === e.tecla)));
      v.teclas[e.tecla].mapa[e.camada] = v.teclas[e.tecla].fabrica[e.camada]!;
      return "remover";
    default:
      return e.op;
  }
}

function startLeds() {
  if (liveLeds) return;
  let t = 0;
  liveLeds = window.setInterval(() => {
    t++;
    const v = views[data.ativo ?? 0];
    const cores = Array.from({ length: 31 }, (_, i) => {
      if (i >= 29) return "#fe0000";
      const k = v.teclas[i];
      const hue = (k.x * 30 + t * 6) % 360;
      return v.luz.efeito === 0 ? k.cor : `hsl(${hue} 80% 55%)`;
    });
    emit({ tipo: "leds", cores });
  }, 120);
}

function startDepth() {
  if (liveDepth) return;
  let t = 0;
  liveDepth = window.setInterval(() => {
    t += 0.08;
    const keys: [number, number][] = [9, 14, 15, 16].map((k, j) => [k, Math.max(0, Math.sin(t * 2 + j * 1.3)) * 3.4]);
    emit({ tipo: "profundidade", teclas: keys.map(([k, d]) => [k, Math.round(d * 100) / 100]) });
  }, 33);
}

export function listen(cb: Listener) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export async function call(cmd: string, a: any): Promise<any> {
  await new Promise((r) => setTimeout(r, 30));
  switch (cmd) {
    case "estado":
      setTimeout(() => emit({ tipo: "status", conectado: true, carregando: false, caminho: "/dev/hidraw16 (simulado)", info: data.info as any, ativo: data.ativo ?? 0, erro: null }), 0);
      return { conectado: true, caminho: "/dev/hidraw16 (simulado)", info: data.info, ativo: data.ativo ?? 0, erro: null };
    case "catalogo":
      return data.catalogo;
    case "perfil":
      return structuredClone(views[a.perfil]);
    case "editar": {
      const before = structuredClone(views);
      const rotulo = applyEdit(a.perfil, a.edicao);
      const item = { id: nextId++, rotulo, perfil: a.perfil, quando: new Date().toLocaleTimeString("pt-BR"), bytes: 3 };
      undo.push({ item, before });
      redo.length = 0;
      emit({ tipo: "perfil", perfil: a.perfil });
      emit({ tipo: "gravado", perfil: a.perfil, rotulo, bytes: 3, desfeito: false });
      hist();
      return { rotulo, bytes: 3 };
    }
    case "desfazer":
    case "refazer": {
      const from = cmd === "desfazer" ? undo : redo;
      const to = cmd === "desfazer" ? redo : undo;
      const e = from.pop();
      if (!e) throw cmd === "desfazer" ? "nada para desfazer" : "nada para refazer";
      const cur = structuredClone(views);
      views = e.before;
      to.push({ item: e.item, before: cur });
      [0, 1, 2].forEach((p) => emit({ tipo: "perfil", perfil: p }));
      emit({ tipo: "gravado", perfil: e.item.perfil ?? 0, rotulo: e.item.rotulo, bytes: e.item.bytes, desfeito: cmd === "desfazer" });
      hist();
      return { rotulo: e.item.rotulo };
    }
    case "historico":
      hist();
      return null;
    case "ao_vivo":
      if (a.tipo === "leds") {
        if (a.ligado) startLeds();
        else if (liveLeds) clearInterval(liveLeds), (liveLeds = null);
      }
      if (a.tipo === "profundidade") {
        if (a.ligado) startDepth();
        else if (liveDepth) clearInterval(liveDepth), (liveDepth = null);
      }
      return a.ligado;
    case "arquivos":
      return {
        pasta: "~/.config/m30he",
        backups: [
          { nome: "20261204-135725-sessao-web", caminho: "/x/1.json", tamanho: 72013, criado: "2026-12-04 13:57:25" },
          { nome: "20261204-135208-sessao-web", caminho: "/x/2.json", tamanho: 72013, criado: "2026-12-04 13:52:08" },
          { nome: "original-20261204-133850", caminho: "/x/0.json", tamanho: 131262, criado: "2026-12-04 13:38:50" },
        ],
        perfis: [{ nome: "competitivo", caminho: "/x/p.json", tamanho: 9000, criado: "2026-12-04 14:00:00", titulo: "Competitivo", de_perfil: 1 }],
      };
    case "guardiao_estado":
      return { definido: true, criado: "2026-12-04 13:40:00", ativo: false, habilitado: false, log: ["guardião ativo (estado de 2026-12-04 13:40:00)", "teclado conectado", "tudo certo, nada mudou"] };
    case "comparar_arquivo":
      return ["luz.brilho: teclado=0 arquivo=100", "tecla W.acionamento: teclado=0.35 arquivo=1.5"];
    case "interpretar_keycode":
      return [16, 0, 4];
    default:
      return null;
  }
}
