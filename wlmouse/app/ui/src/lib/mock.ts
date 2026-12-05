// Mouse simulado para abrir a interface no navegador (npm run dev) sem o app.
// Imita o driver em Rust: grava, devolve o perfil conferido, guarda histórico.
import type { Backup, Edicao, Evento, Funcao, ItemBackup, ItemHistorico, Macro, Perfil, Receptor } from "./types";
import { nomeCombinacao } from "./teclas";

const MIDIA: [number, string][] = [
  [0xcd, "Tocar / pausar"], [0xb5, "Próxima faixa"], [0xb6, "Faixa anterior"], [0xb7, "Parar"], [0xe9, "Volume +"],
  [0xea, "Volume −"], [0xe2, "Mudo"], [0x183, "Abrir player de mídia"], [0x192, "Calculadora"], [0x194, "Explorador de arquivos"],
  [0x223, "Navegador (página inicial)"], [0x18a, "E-mail"], [0x6f, "Brilho da tela +"], [0x70, "Brilho da tela −"],
];
const NOME_BOTAO = ["Botão esquerdo", "Botão direito", "Clique da roda", "Lateral da frente", "Lateral de trás"];
const PADRAO = [1, 2, 3, 5, 4];

function descrever(f: Funcao): string {
  switch (f.tipo) {
    case "desligado": return "Desativado";
    case "mouse": return ({ 1: "Clique esquerdo", 2: "Clique direito", 3: "Clique do meio", 4: "Voltar", 5: "Avançar" } as Record<number, string>)[f.valor] ?? "Botão";
    case "rolagem": return f.valor === 0x10 ? "Rolar para cima" : "Rolar para baixo";
    case "dpi": return f.valor === 1 ? "DPI +" : f.valor === 2 ? "DPI −" : f.valor === 6 ? "Trocar estágio de DPI" : `Travar DPI em ${f.dpi}`;
    case "tecla": return nomeCombinacao(f.mods ?? 0, f.valor);
    case "midia": return MIDIA.find(([c]) => c === f.valor)?.[1] ?? "Mídia";
    case "macro": {
      const m = macros.find((x) => x.id === f.valor);
      const modo = f.modo === 0x11 ? " (enquanto segurar)" : f.modo === 0x12 ? " (liga/desliga)" : (f.vezes ?? 1) > 1 ? ` (${f.vezes}×)` : "";
      return `Macro ${f.valor}${m?.nome ? ` · ${m.nome}` : ""}${modo}`;
    }
    default: return "Função desconhecida";
  }
}

const fn = (tipo: Funcao["tipo"], valor: number, extra: Partial<Funcao> = {}): Funcao => {
  const f = { tipo, valor, nome: "", ...extra } as Funcao;
  f.nome = descrever(f);
  return f;
};

function perfilPadrao(): Perfil {
  const cores = ["#ff0000", "#0000ff", "#00ff00", "#ff00ff", "#ffff00", "#ffffff"];
  return {
    polling: 1000, lod: 1, sono: 1, debounce: 0, angulo: 0, motion_sync: false, ripple: false, snap: false,
    alta_velocidade: false, turbo: false, combinacao: true, dpi_xy: false, dpi_ativo: 2,
    estagios: [400, 800, 1600, 3200, 6400].map((v, i) => ({ x: v, y: v, cor: cores[i] })),
    botoes: PADRAO.map((c) => fn("mouse", c)),
  };
}

const copia = <T>(v: T): T => JSON.parse(JSON.stringify(v));

let perfis: Perfil[] = [perfilPadrao(), perfilPadrao(), perfilPadrao()];
perfis[0].polling = 2000;
perfis[0].motion_sync = true;
perfis[0].estagios = [{ x: 800, y: 800, cor: "#f5c400" }, { x: 1600, y: 1600, cor: "#0000ff" }, { x: 3200, y: 3200, cor: "#00ff00" }];
perfis[0].dpi_ativo = 0;
perfis[0].botoes[3] = fn("tecla", 0x06, { mods: 1 });
let nomes = ["Jogo", "", "Trabalho"];
let ativo = 0;
let receptor: Receptor = { efeito: 4, brilho: 80, velocidade: 3, cor: "#f5c400" };
let macros: Macro[] = [
  { id: 1, nome: "Copiar e colar", eventos: [
    { tipo: "modificador", bit: 1, desce: true }, { tipo: "espera", ms: 20 }, { tipo: "tecla", uso: 6, desce: true },
    { tipo: "espera", ms: 30 }, { tipo: "tecla", uso: 6, desce: false }, { tipo: "espera", ms: 20 },
    { tipo: "modificador", bit: 1, desce: false }, { tipo: "espera", ms: 120 }, { tipo: "modificador", bit: 1, desce: true },
    { tipo: "tecla", uso: 0x19, desce: true }, { tipo: "espera", ms: 30 }, { tipo: "tecla", uso: 0x19, desce: false },
    { tipo: "modificador", bit: 1, desce: false },
  ] },
];
let bateria = { nivel: 76, carregando: false };
const backups = new Map<string, Backup>();

type Hist = { item: ItemHistorico; antes: Perfil; depois: Perfil };
const desfazerP: Hist[] = [];
const refazerP: Hist[] = [];
let histId = 1;

const ouvintes = new Set<(e: Evento) => void>();
const emit = (e: Evento) => ouvintes.forEach((cb) => cb(e));
const espera = (ms: number) => new Promise((r) => setTimeout(r, ms));

const info = {
  modelo: "BEAST MAX", ligacao: "receptor_8k" as const, caminho: "/dev/hidraw11 (simulado)", fw_mouse: "1.0.2.13", fw_receptor: "1.0.2.7",
  eid: 0xff01, perfis: 3, dpi_max: 30000, dpi_passo: 50, estagios_max: 6,
  polling_opcoes: [125, 250, 500, 1000, 2000, 4000, 8000], lod_opcoes: [0.7, 1, 2],
};
const status = (): Evento => ({ tipo: "status", conectado: true, mouse: "pronto", info, ativo, erro: null });

function rotulo(e: Edicao): string {
  const sim = (v: boolean) => (v ? "ligado" : "desligado");
  switch (e.campo) {
    case "polling": return `Polling em ${e.valor} Hz`;
    case "lod": return `LOD em ${String(e.valor).replace(".", ",")} mm`;
    case "sono": return e.valor === 0 ? "Mouse nunca dorme" : `Dormir depois de ${e.valor} min`;
    case "debounce": return `Atraso do clique em ${e.valor} ms`;
    case "angulo": return `Correção de ângulo em ${e.valor}°`;
    case "dpi_ativo": return `Estágio de DPI ${e.valor + 1} em uso`;
    case "estagios": return "Estágios de DPI";
    case "botao": return `${NOME_BOTAO[e.botao]}: ${descrever(e.valor)}`;
    case "motion_sync": return `Motion Sync ${sim(e.valor)}`;
    case "ripple": return `Controle de ondulação ${sim(e.valor)}`;
    case "snap": return `Correção de linha reta ${sim(e.valor)}`;
    case "alta_velocidade": return `Modo de alta velocidade ${sim(e.valor)}`;
    case "turbo": return `Modo turbo ${sim(e.valor)}`;
    case "combinacao": return `Atalhos de combinação ${sim(e.valor)}`;
    case "dpi_xy": return `DPI X/Y separado ${sim(e.valor)}`;
  }
}

function aplicar(p: Perfil, e: Edicao) {
  switch (e.campo) {
    case "estagios":
      p.estagios = e.valor.map((s) => ({ x: Math.round(s.x / 50) * 50, y: Math.round((p.dpi_xy ? s.y : s.x) / 50) * 50, cor: s.cor.toLowerCase() }));
      p.dpi_ativo = Math.min(p.dpi_ativo, p.estagios.length - 1);
      break;
    case "botao": {
      if (e.botao === 0 || p.botoes.every((f, i) => i === e.botao || !(f.tipo === "mouse" && f.valor === 1))) {
        if (!(e.valor.tipo === "mouse" && e.valor.valor === 1) && !p.botoes.some((f, i) => i !== e.botao && f.tipo === "mouse" && f.valor === 1))
          throw "Algum botão precisa continuar sendo o clique esquerdo.";
      }
      p.botoes[e.botao] = fn(e.valor.tipo, e.valor.valor, { ...e.valor });
      break;
    }
    case "turbo":
      if (e.valor && !p.alta_velocidade) throw "O turbo precisa do modo de alta velocidade ligado.";
      p.turbo = e.valor;
      break;
    case "alta_velocidade":
      p.alta_velocidade = e.valor;
      if (!e.valor) p.turbo = false;
      break;
    case "dpi_xy":
      p.dpi_xy = e.valor;
      if (!e.valor) p.estagios = p.estagios.map((s) => ({ ...s, y: s.x }));
      break;
    default:
      (p as unknown as Record<string, unknown>)[e.campo] = e.valor;
  }
}

function historico() {
  emit({ tipo: "historico", desfazer: desfazerP.map((h) => h.item).reverse(), refazer: refazerP.map((h) => h.item).reverse() });
}

function salvarBackup(etiqueta: string): string {
  const d = new Date();
  const z = (n: number) => String(n).padStart(2, "0");
  const carimbo = `${d.getFullYear()}${z(d.getMonth() + 1)}${z(d.getDate())}-${z(d.getHours())}${z(d.getMinutes())}${z(d.getSeconds())}`;
  const caminho = `~/.config/wlmouse/backups/${etiqueta}-${carimbo}.json`;
  backups.set(caminho, {
    formato: "wlmouse-backup/1", criado: d.toISOString().slice(0, 19).replace("T", " "), firmware: info.fw_mouse,
    ativo, perfis: copia(perfis), nomes: [...nomes], macros: copia(macros), receptor: { ...receptor },
  });
  return caminho;
}
salvarBackup("original");

export async function call(cmd: string, a: Record<string, any> = {}): Promise<unknown> {
  await espera(cmd === "catalogo" || cmd === "estado" ? 0 : 60 + Math.random() * 90);
  switch (cmd) {
    case "estado":
    case "recarregar": return status();
    case "perfil": return copia(perfis[a.perfil]);
    case "catalogo": {
      const funcoes = [
        ...PADRAO.map((c) => ({ grupo: "Mouse", funcao: fn("mouse", c) })),
        { grupo: "Rolagem", funcao: fn("rolagem", 0x10) },
        { grupo: "Rolagem", funcao: fn("rolagem", 0x11) },
        ...[6, 1, 2].map((d) => ({ grupo: "DPI", funcao: fn("dpi", d) })),
        ...MIDIA.map(([c]) => ({ grupo: "Mídia e atalhos", funcao: fn("midia", c) })),
        { grupo: "Outros", funcao: fn("desligado", 0) },
      ];
      return { funcoes };
    }
    case "editar": {
      const p = perfis[a.perfil];
      const antes = copia(p);
      const e = a.edicao as Edicao;
      aplicar(p, e);
      const item = { id: histId++, perfil: a.perfil, rotulo: rotulo(e), quando: new Date().toISOString() };
      desfazerP.push({ item, antes, depois: copia(p) });
      refazerP.length = 0;
      historico();
      emit({ tipo: "gravado", perfil: a.perfil, rotulo: item.rotulo, desfeito: false });
      return copia(p);
    }
    case "desfazer":
    case "refazer": {
      const h = (cmd === "desfazer" ? desfazerP : refazerP).pop();
      if (!h) throw "nada para desfazer";
      perfis[h.item.perfil] = copia(cmd === "desfazer" ? h.antes : h.depois);
      (cmd === "desfazer" ? refazerP : desfazerP).push(h);
      historico();
      emit({ tipo: "perfil", perfil: h.item.perfil });
      emit({ tipo: "gravado", perfil: h.item.perfil, rotulo: h.item.rotulo, desfeito: cmd === "desfazer" });
      return { perfil: h.item.perfil };
    }
    case "ativar_perfil":
      ativo = a.perfil;
      emit({ tipo: "ativo", perfil: ativo });
      return ativo;
    case "nomes": return [...nomes];
    case "nome_perfil":
      nomes[a.perfil] = String(a.nome).slice(0, 24);
      return nomes[a.perfil];
    case "receptor": return { ...receptor };
    case "gravar_receptor":
      receptor = { ...a.receptor };
      return { ...receptor };
    case "macros": return copia(macros);
    case "gravar_macro":
      macros = [...macros.filter((m) => m.id !== a.dados.id), copia(a.dados)].sort((x, y) => x.id - y.id);
      return copia(macros);
    case "apagar_macro":
      macros = macros.filter((m) => m.id !== a.id);
      perfis.forEach((p, i) => p.botoes.forEach((f, b) => {
        if (f.tipo === "macro" && f.valor === a.id) {
          p.botoes[b] = fn("mouse", PADRAO[b]);
          emit({ tipo: "perfil", perfil: i });
        }
      }));
      return copia(macros);
    case "bateria": return { ...bateria };
    case "backup_agora": return { caminho: salvarBackup(a.etiqueta) };
    case "exportar": return { caminho: "~/beast-max.json" };
    case "backups": {
      const lista: ItemBackup[] = [...backups.entries()].map(([caminho, b]) => ({
        caminho, nome: caminho.split("/").pop()!.replace(".json", ""), criado: b.criado, firmware: b.firmware, valido: true,
      }));
      lista.sort((x, y) => (y.criado ?? "").localeCompare(x.criado ?? ""));
      return { pasta: "~/.config/wlmouse/backups", lista };
    }
    case "ler_backup": {
      const b = backups.get(a.caminho);
      if (!b) throw "arquivo não encontrado";
      return copia(b);
    }
    case "escolher_arquivo": return [...backups.keys()][0] ?? null;
    case "abrir_pasta": return null;
    case "restaurar": {
      const b = backups.get(a.caminho)!;
      salvarBackup("antes-de-restaurar");
      const lista: number[] = a.perfis ?? [0, 1, 2];
      for (const p of lista) {
        perfis[p] = copia(b.perfis[p]);
        nomes[p] = b.nomes[p] ?? "";
      }
      if (!a.perfis) {
        macros = copia(b.macros);
        if (b.receptor) receptor = { ...b.receptor };
      }
      desfazerP.length = refazerP.length = 0;
      historico();
      return { ok: true };
    }
    case "copiar_perfil":
      perfis[a.para] = copia(perfis[a.de]);
      return { ok: true };
    case "reset_perfil":
      salvarBackup("antes-de-resetar-perfil");
      perfis[a.perfil] = perfilPadrao();
      emit({ tipo: "perfil", perfil: a.perfil });
      return { ok: true };
    case "reset_fabrica": {
      const c = salvarBackup("antes-do-reset-de-fabrica");
      perfis = [perfilPadrao(), perfilPadrao(), perfilPadrao()];
      nomes = ["", "", ""];
      macros = [];
      receptor = { efeito: 4, brilho: 100, velocidade: 3, cor: "#ffffff" };
      [0, 1, 2].forEach((p) => emit({ tipo: "perfil", perfil: p }));
      return { backup: c };
    }
    case "teste":
      teste(a.ligado);
      return a.ligado;
  }
  throw `comando desconhecido: ${cmd}`;
}

// teste ao vivo: o movimento do mouse do navegador vira relatórios simulados
let pararTeste: (() => void) | null = null;
function teste(ligar: boolean) {
  pararTeste?.();
  pararTeste = null;
  if (!ligar) return;
  let n = 0;
  const t0 = performance.now();
  const mov = () => (n += 8);
  const desce = (e: MouseEvent) => emit({ tipo: "clique", botao: e.button === 1 ? 2 : e.button === 2 ? 1 : e.button, desceu: true, ms: Math.round(performance.now() - t0) });
  const sobe = (e: MouseEvent) => emit({ tipo: "clique", botao: e.button === 1 ? 2 : e.button === 2 ? 1 : e.button, desceu: false, ms: Math.round(performance.now() - t0) });
  window.addEventListener("mousemove", mov);
  window.addEventListener("mousedown", desce);
  window.addEventListener("mouseup", sobe);
  const id = setInterval(() => {
    emit({ tipo: "movimento", relatorios: n, hz: Math.min(n * 4, perfis[ativo].polling), botoes: 0, dx: 0, dy: 0 });
    n = 0;
  }, 250);
  pararTeste = () => {
    clearInterval(id);
    window.removeEventListener("mousemove", mov);
    window.removeEventListener("mousedown", desce);
    window.removeEventListener("mouseup", sobe);
  };
}

export async function listen(cb: (e: Evento) => void): Promise<() => void> {
  ouvintes.add(cb);
  setTimeout(() => {
    cb(status());
    cb({ tipo: "bateria", ...bateria });
  }, 0);
  setInterval(() => {
    bateria = { ...bateria, nivel: Math.max(5, bateria.nivel - 1) };
    cb({ tipo: "bateria", ...bateria });
  }, 120000);
  return () => ouvintes.delete(cb);
}
