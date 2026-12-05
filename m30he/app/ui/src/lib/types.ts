export type Code = [number, number, number];

export interface CodeView {
  code: Code;
  nome: string;
  rotulo: string;
  cat: string;
  perigo: boolean;
}

export interface Trigger {
  modo: "normal" | "rt" | "rt_continuo";
  prioridade: number;
  acionamento: number;
  rt_desce: number;
  rt_sobe: number;
  zm_press: number;
  zm_solta: number;
  switch: number;
}

export interface KeyView {
  i: number;
  nome: string;
  x: number;
  y: number;
  w: number;
  curso: Trigger;
  bruto_curso: number[];
  cor: string;
  mapa: CodeView[];
  fabrica: (CodeView | null)[];
}

export interface Light {
  efeito: number;
  efeito_nome: string;
  brilho: number;
  velocidade: number;
  direcao: number;
  cor_unica: boolean;
  cor: string;
}

export interface Performance {
  polling_hz: number;
  tick_hz: number;
  anti_bounce: string;
  ultrarrapido: boolean;
  estabilidade: boolean;
  trava_win: boolean;
  trava_alt_tab: boolean;
  trava_alt_f4: boolean;
}

export interface DksAction {
  code: Code;
  barras: [number, number, number, number];
}
export interface Dks {
  pontos: [number, number, number, number];
  acoes: [DksAction, DksAction, DksAction, DksAction];
}
export interface Mt {
  tocar: Code;
  segurar: Code;
  tempo_ms: number;
}

export type Binding =
  | { tipo: "dks"; camada: number; tecla: number; slot: number; dks: Dks }
  | { tipo: "tgl"; camada: number; tecla: number; slot: number; code: Code }
  | { tipo: "mt"; camada: number; tecla: number; slot: number; mt: Mt }
  | { tipo: "par"; camada: number; modo: "rs" | "socd" | "oks"; a: number; b: number; slot_a: number; slot_b: number }
  | { tipo: "macro"; camada: number; tecla: number; id: number; modo: number };

export interface MacroAction {
  tipo: "tecla" | "mouse";
  codigo: number;
  aperta: boolean;
  espera: number;
}

export interface ProfileView {
  perfil: number;
  inicializado: boolean;
  luz: Light;
  desempenho: Performance;
  depuracao: boolean;
  teclas: KeyView[];
  avancadas: Binding[];
  macros: MacroAction[][];
  macros_uso: { usado: number; total: number };
  func_bruto: number[];
}

export interface CatalogItem {
  code: Code;
  name: string;
  label: string;
  cat: string;
  danger: boolean;
}

export interface Catalog {
  keycodes: CatalogItem[];
  efeitos: string[];
  layout: { name: string; x: number; y: number; w: number }[];
  switches: { nome: string; curso: number }[];
  macros_capacidade: number;
}

export interface Info {
  fw: string;
  fw_raw: number;
  build: string;
  keycode_new: number;
}

export interface HistItem {
  id: number;
  rotulo: string;
  perfil: number | null;
  quando: string;
  bytes: number;
}

export type DevEvent =
  | { tipo: "status"; conectado: boolean; carregando: boolean; caminho: string | null; info: Info | null; ativo: number | null; erro: string | null }
  | { tipo: "perfil"; perfil: number }
  | { tipo: "ativo"; perfil: number }
  | { tipo: "historico"; desfazer: HistItem[]; refazer: HistItem[] }
  | { tipo: "gravado"; perfil: number; rotulo: string; bytes: number; desfeito: boolean }
  | { tipo: "leds"; cores: string[] }
  | { tipo: "profundidade"; teclas: [number, number][] }
  | { tipo: "calibracao"; teclas: [number, number][] }
  | { tipo: "aviso"; msg: string };

export type Edit =
  | { op: "luz"; patch: Partial<Omit<Light, "efeito_nome">> }
  | { op: "desempenho"; patch: Partial<Performance> }
  | { op: "curso"; teclas: number[]; patch: Partial<Trigger> }
  | { op: "cores"; teclas: number[]; cor: string }
  | { op: "cores_todas"; cores: string[] }
  | { op: "mapa"; camada: number; teclas: number[]; code: Code }
  | { op: "mapa_fabrica"; camada: number | null; teclas: number[] }
  | { op: "dks"; camada: number; tecla: number; dks: Dks }
  | { op: "mt"; camada: number; tecla: number; mt: Mt }
  | { op: "tgl"; camada: number; tecla: number; code: Code }
  | { op: "par"; modo: "rs" | "socd" | "oks"; camada: number; a: number; b: number; acionamento: number; rt_desce: number; rt_sobe: number; prioridade: number }
  | { op: "remover_avancada"; camada: number; tecla: number }
  | { op: "macro_salvar"; id: number; acoes: MacroAction[] }
  | { op: "macro_ligar"; camada: number; tecla: number; id: number; modo: number }
  | { op: "aplicar_perfil"; perfil: unknown; usar_bruto?: boolean };
