// Fotos oficiais (baixadas por scripts/baixar-imagens.sh para public/oficial/).
// A variante de cor do mouse vem do EID (0xFF01…0xFF04); sem foto, o app usa o desenho.

const cache = new Map<string, Promise<boolean>>();

function existe(url: string): Promise<boolean> {
  if (!cache.has(url)) {
    cache.set(
      url,
      new Promise((ok) => {
        const img = new Image();
        img.onload = () => ok(true);
        img.onerror = () => ok(false);
        img.src = url;
      }),
    );
  }
  return cache.get(url)!;
}

export async function fotoMouse(eid: number | null): Promise<string | null> {
  const cand: string[] = [];
  // o firmware às vezes responde só o número da variante (1..4) ou o código antigo (0x2552/0x2553)
  const v = eid === 0x2552 ? 0xff01 : eid === 0x2553 ? 0xff03 : eid && eid >= 1 && eid <= 4 ? 0xff00 + eid : eid;
  if (v && v >= 0xff01 && v <= 0xff04) cand.push(`oficial/mouse-${v.toString(16)}.png`);
  cand.push("oficial/mouse-ff01.png");
  for (const u of cand) if (await existe(u)) return u;
  return null;
}

export async function fotoReceptor(): Promise<string | null> {
  return (await existe("oficial/receptor.png")) ? "oficial/receptor.png" : null;
}
