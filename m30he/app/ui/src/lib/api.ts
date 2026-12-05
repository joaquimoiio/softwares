// Ponte com o driver em Rust. Dentro do app (Tauri) usa invoke/listen; aberto no
// navegador comum usa um teclado simulado com os dados do backup original.
import type { DevEvent } from "./types";

export const IS_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Listener = (e: DevEvent) => void;

let mock: typeof import("./mock") | null = null;
async function getMock() {
  if (!mock) mock = await import("./mock");
  return mock;
}

export async function call<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (IS_TAURI) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return (await getMock()).call(cmd, args) as Promise<T>;
}

export async function onDeviceEvent(cb: Listener): Promise<() => void> {
  if (IS_TAURI) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<DevEvent>("m30he", (e) => cb(e.payload));
  }
  return (await getMock()).listen(cb);
}
