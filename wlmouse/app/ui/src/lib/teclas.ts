// KeyboardEvent.code → uso HID (para "aperte a tecla" e gravação de macros).
const mapa: Record<string, number> = {
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c, Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f,
  BracketRight: 0x30, Backslash: 0x31, Semicolon: 0x33, Quote: 0x34, Backquote: 0x35, Comma: 0x36, Period: 0x37,
  Slash: 0x38, CapsLock: 0x39, PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48, Insert: 0x49, Home: 0x4a, PageUp: 0x4b,
  Delete: 0x4c, End: 0x4d, PageDown: 0x4e, ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52,
  NumLock: 0x53, NumpadDivide: 0x54, NumpadMultiply: 0x55, NumpadSubtract: 0x56, NumpadAdd: 0x57, NumpadEnter: 0x58,
  NumpadDecimal: 0x63, IntlBackslash: 0x64, ContextMenu: 0x65, IntlRo: 0x87,
};
for (let i = 0; i < 26; i++) mapa["Key" + String.fromCharCode(65 + i)] = 0x04 + i;
for (let i = 1; i <= 9; i++) mapa["Digit" + i] = 0x1d + i;
mapa.Digit0 = 0x27;
for (let i = 1; i <= 12; i++) mapa["F" + i] = 0x39 + i;
for (let i = 13; i <= 24; i++) mapa["F" + i] = 0x5b + i;
for (let i = 1; i <= 9; i++) mapa["Numpad" + i] = 0x58 + i;
mapa.Numpad0 = 0x62;

/** bit do modificador (Ctrl 1, Shift 2, Alt 4, Win 8, direitos 16..128) */
const MODS: Record<string, number> = {
  ControlLeft: 1, ShiftLeft: 2, AltLeft: 4, MetaLeft: 8, OSLeft: 8,
  ControlRight: 16, ShiftRight: 32, AltRight: 64, MetaRight: 128, OSRight: 128,
};

export function usoDe(code: string): number | null {
  return mapa[code] ?? null;
}

export function modDe(code: string): number | null {
  return MODS[code] ?? null;
}

export function modsDoEvento(e: KeyboardEvent): number {
  return (e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0) | (e.metaKey ? 8 : 0);
}

const NOMES: Record<number, string> = {
  0x28: "Enter", 0x29: "Esc", 0x2a: "Backspace", 0x2b: "Tab", 0x2c: "Espaço", 0x2d: "-", 0x2e: "=", 0x2f: "[", 0x30: "]",
  0x31: "\\", 0x33: ";", 0x34: "'", 0x35: "`", 0x36: ",", 0x37: ".", 0x38: "/", 0x39: "Caps Lock", 0x46: "Print Screen",
  0x47: "Scroll Lock", 0x48: "Pause", 0x49: "Insert", 0x4a: "Home", 0x4b: "Page Up", 0x4c: "Delete", 0x4d: "End",
  0x4e: "Page Down", 0x4f: "→", 0x50: "←", 0x51: "↓", 0x52: "↑", 0x53: "Num Lock", 0x54: "Num /", 0x55: "Num *",
  0x56: "Num -", 0x57: "Num +", 0x58: "Num Enter", 0x63: "Num ,", 0x64: "\\ (ABNT)", 0x65: "Menu", 0x87: "/ (ABNT)",
};

export function nomeTecla(u: number): string {
  if (u >= 0x04 && u <= 0x1d) return String.fromCharCode(61 + u);
  if (u >= 0x1e && u <= 0x26) return String(u - 0x1d);
  if (u === 0x27) return "0";
  if (u >= 0x3a && u <= 0x45) return "F" + (u - 0x39);
  if (u >= 0x68 && u <= 0x73) return "F" + (u - 0x5b);
  if (u >= 0x59 && u <= 0x61) return "Num " + (u - 0x58);
  if (u === 0x62) return "Num 0";
  return NOMES[u] ?? `tecla ${u}`;
}

export const NOMES_MODS: [number, string][] = [
  [1, "Ctrl"], [2, "Shift"], [4, "Alt"], [8, "Win"], [16, "Ctrl dir."], [32, "Shift dir."], [64, "AltGr"], [128, "Win dir."],
];

export function nomeCombinacao(mods: number, uso: number): string {
  const p = NOMES_MODS.filter(([b]) => mods & b).map(([, n]) => n);
  if (uso) p.push(nomeTecla(uso));
  return p.join("+");
}
