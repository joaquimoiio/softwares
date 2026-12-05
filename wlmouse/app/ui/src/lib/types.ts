// Contrato com o driver em Rust (wlmouse-core). Tudo em unidades humanas:
// Hz, mm, ms, minutos, graus, DPI, cores "#rrggbb".

export type Ligacao = "receptor_8k" | "receptor_1k" | "cabo" | "outro";

export interface Info {
  modelo: string;
  ligacao: Ligacao;
  caminho: string;
  fw_mouse: string | null;
  fw_receptor: string | null;
  eid: number | null;
  perfis: number;
  dpi_max: number;
  dpi_passo: number;
  estagios_max: number;
  polling_opcoes: number[];
  lod_opcoes: number[];
}

export interface Bateria {
  nivel: number;
  carregando: boolean;
}

export type EstadoMouse = "procurando" | "lendo" | "pronto" | "dormindo";

export interface Estagio {
  x: number;
  y: number;
  cor: string;
}

export type TipoFuncao =
  | "mouse"
  | "dpi"
  | "rolagem"
  | "tecla"
  | "midia"
  | "macro"
  | "desligado"
  | "outro";

export interface Funcao {
  tipo: TipoFuncao;
  /** código dentro do tipo (ex.: botão do mouse, uso HID da tecla) */
  valor: number;
  /** modificadores do teclado (Ctrl=1 Shift=2 Alt=4 Win=8) */
  mods?: number;
  /** repetição da macro */
  modo?: number;
  vezes?: number;
  /** DPI travado enquanto segura */
  dpi?: number;
  /** função desconhecida: bytes crus, preservados */
  bruto?: number[];
  nome: string;
}

export interface Perfil {
  polling: number;
  lod: number;
  sono: number;
  debounce: number;
  angulo: number;
  motion_sync: boolean;
  ripple: boolean;
  snap: boolean;
  alta_velocidade: boolean;
  turbo: boolean;
  combinacao: boolean;
  dpi_xy: boolean;
  dpi_ativo: number;
  estagios: Estagio[];
  botoes: Funcao[];
}

export interface Receptor {
  /** 0 apagado, 4 cor fixa, 5 respiração */
  efeito: number;
  /** 0..100 % */
  brilho: number;
  /** 1..6 */
  velocidade: number;
  cor: string;
}

export type EventoMacro =
  | { tipo: "tecla"; uso: number; desce: boolean }
  | { tipo: "modificador"; bit: number; desce: boolean }
  | { tipo: "botoes"; mascara: number }
  | { tipo: "roda"; cima: boolean }
  | { tipo: "espera"; ms: number };

export interface Macro {
  id: number;
  nome: string;
  eventos: EventoMacro[];
}

export interface Backup {
  formato: string;
  criado: string;
  firmware: string | null;
  ativo: number;
  perfis: Perfil[];
  nomes: string[];
  macros: Macro[];
  receptor: Receptor | null;
}

export interface ItemBackup {
  caminho: string;
  nome: string;
  criado: string | null;
  firmware: string | null;
  valido: boolean;
}

/** Uma mudança pedida pela interface. */
export type Edicao =
  | { campo: "polling" | "lod" | "sono" | "debounce" | "angulo" | "dpi_ativo"; valor: number }
  | { campo: "motion_sync" | "ripple" | "snap" | "alta_velocidade" | "turbo" | "combinacao" | "dpi_xy"; valor: boolean }
  | { campo: "estagios"; valor: Estagio[] }
  | { campo: "botao"; botao: number; valor: Funcao };

export interface ItemHistorico {
  id: number;
  perfil: number;
  rotulo: string;
  quando: string;
}

export interface OpcaoFuncao {
  grupo: string;
  funcao: Funcao;
}

export interface Catalogo {
  funcoes: OpcaoFuncao[];
}

export type Evento =
  | {
      tipo: "status";
      conectado: boolean;
      mouse: EstadoMouse;
      info: Info | null;
      ativo: number | null;
      erro: string | null;
    }
  | { tipo: "bateria"; nivel: number; carregando: boolean }
  | { tipo: "perfil"; perfil: number }
  | { tipo: "ativo"; perfil: number }
  | { tipo: "historico"; desfazer: ItemHistorico[]; refazer: ItemHistorico[] }
  | { tipo: "gravado"; perfil: number; rotulo: string; desfeito: boolean }
  | { tipo: "movimento"; relatorios: number; hz: number; botoes: number; dx: number; dy: number }
  | { tipo: "clique"; botao: number; desceu: boolean; ms: number }
  | { tipo: "aviso"; msg: string };
