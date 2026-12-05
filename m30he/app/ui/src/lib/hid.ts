// KeyboardEvent.code → HID usage (para "aperte a tecla" e gravação de macros).
const map: Record<string, number> = {
  Enter: 40, Escape: 41, Backspace: 42, Tab: 43, Space: 44, Minus: 45, Equal: 46, BracketLeft: 47,
  BracketRight: 48, Backslash: 49, Semicolon: 51, Quote: 52, Backquote: 53, Comma: 54, Period: 55,
  Slash: 56, CapsLock: 57, PrintScreen: 70, ScrollLock: 71, Pause: 72, Insert: 73, Home: 74, PageUp: 75,
  Delete: 76, End: 77, PageDown: 78, ArrowRight: 79, ArrowLeft: 80, ArrowDown: 81, ArrowUp: 82,
  NumLock: 83, NumpadDivide: 84, NumpadMultiply: 85, NumpadSubtract: 86, NumpadAdd: 87, NumpadEnter: 88,
  NumpadDecimal: 99, IntlBackslash: 100, ContextMenu: 101, NumpadEqual: 103, IntlRo: 135, IntlYen: 137,
  ControlLeft: 224, ShiftLeft: 225, AltLeft: 226, MetaLeft: 227, OSLeft: 227,
  ControlRight: 228, ShiftRight: 229, AltRight: 230, MetaRight: 231, OSRight: 231,
};
for (let i = 0; i < 26; i++) map["Key" + String.fromCharCode(65 + i)] = 4 + i;
for (let i = 1; i <= 9; i++) map["Digit" + i] = 29 + i;
map.Digit0 = 39;
for (let i = 1; i <= 12; i++) map["F" + i] = 57 + i;
for (let i = 13; i <= 24; i++) map["F" + i] = 91 + i;
for (let i = 1; i <= 9; i++) map["Numpad" + i] = 88 + i;
map.Numpad0 = 98;

export function hidFromCode(code: string): number | null {
  return map[code] ?? null;
}

const names: Record<number, string> = {
  40: "Enter", 41: "Esc", 42: "⌫", 43: "Tab", 44: "Espaço", 45: "-", 46: "=", 47: "[", 48: "]", 49: "\\",
  51: ";", 52: "'", 53: "`", 54: ",", 55: ".", 56: "/", 57: "Caps", 70: "PrtSc", 71: "ScrLk", 72: "Pause",
  73: "Ins", 74: "Home", 75: "PgUp", 76: "Del", 77: "End", 78: "PgDn", 79: "→", 80: "←", 81: "↓", 82: "↑",
  224: "Ctrl", 225: "Shift", 226: "Alt", 227: "Win", 228: "RCtrl", 229: "RShift", 230: "AltGr", 231: "RWin",
};

export function hidLabel(u: number): string {
  if (u >= 4 && u <= 29) return String.fromCharCode(61 + u);
  if (u >= 30 && u <= 39) return String((u - 29) % 10);
  if (u >= 58 && u <= 69) return "F" + (u - 57);
  if (u >= 104 && u <= 115) return "F" + (u - 91);
  if (u >= 89 && u <= 98) return "Num " + ((u - 88) % 10);
  return names[u] ?? `hid${u}`;
}

/** Monta o keycode de 3 bytes de um evento de teclado (com modificadores). */
export function codeFromEvent(e: KeyboardEvent): [number, number, number] | null {
  const u = hidFromCode(e.code);
  if (u === null) return null;
  if (u >= 224) return [16, 1 << (u - 224), 0];
  let m = 0;
  if (e.ctrlKey) m |= 1;
  if (e.shiftKey) m |= 2;
  if (e.altKey) m |= 4;
  if (e.metaKey) m |= 8;
  return [16, m, u];
}

export const MOUSE_NAMES: Record<number, string> = { 1: "Clique esquerdo", 2: "Clique direito", 4: "Clique do meio", 8: "Avançar", 16: "Voltar" };
