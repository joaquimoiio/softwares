// Ponte com o driver em Rust. Dentro do app (Tauri) usa invoke/listen; aberto no
// navegador comum (npm run dev) usa um mouse simulado.
import type { Evento } from "./types";

export const NO_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

let mock: typeof import("./mock") | null = null;
async function simulado() {
  if (!mock) mock = await import("./mock");
  return mock;
}

export async function call<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (NO_APP) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return (await simulado()).call(cmd, args) as Promise<T>;
}

export async function ouvir(cb: (e: Evento) => void): Promise<() => void> {
  if (NO_APP) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<Evento>("wlmouse", (e) => cb(e.payload));
  }
  return (await simulado()).listen(cb);
}
