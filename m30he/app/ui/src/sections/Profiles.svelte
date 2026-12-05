<script lang="ts">
  import { onMount } from "svelte";
  import { Download, BookmarkPlus, Copy, FolderOpen, History, ShieldCheck, Trash2, RotateCcw, GitCompare, Save } from "@lucide/svelte";
  import Modal from "../components/Modal.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { app, edit, toast } from "../lib/state.svelte";
  import { call } from "../lib/api";
  import { trigGroups, isRemapped } from "../lib/util";

  interface FileEntry { nome: string; caminho: string; tamanho: number; criado: string | null; titulo?: string | null; de_perfil?: number | null }
  let files = $state<{ backups: FileEntry[]; perfis: FileEntry[]; pasta: string } | null>(null);
  let guard = $state<{ definido: boolean; criado: string | null; ativo: boolean; habilitado: boolean; log: string[] } | null>(null);

  // modal de comparação/aplicação
  let preview = $state<null | { titulo: string; caminho: string; tipo: "perfil" | "backup"; perfil: number; diffs: string[] | null; json?: unknown; perfis: boolean[] }>(null);
  let copyFrom = $state<number | null>(null);
  let saveName = $state<{ perfil: number; nome: string } | null>(null);

  async function refresh() {
    files = await call("arquivos");
    guard = await call("guardiao_estado").catch(() => null);
  }
  onMount(refresh);

  function when(f: FileEntry) {
    const m = f.nome.match(/^(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})-?(.*)$/);
    if (m) return { data: `${m[3]}/${m[2]} ${m[4]}:${m[5]}`, tag: m[7].replace(/-/g, " ") || "backup" };
    if (f.nome.startsWith("original")) return { data: f.criado ?? "", tag: "original (estado de quando começamos)" };
    return { data: f.criado ?? "", tag: f.nome };
  }

  async function openPreview(f: FileEntry, tipo: "perfil" | "backup", perfil = app.editando) {
    preview = { titulo: f.titulo ?? when(f).tag, caminho: f.caminho, tipo, perfil, diffs: null, perfis: [true, true, true] };
    await loadDiff();
  }
  async function loadDiff() {
    if (!preview) return;
    preview.diffs = null;
    try {
      preview.diffs = await call<string[]>("comparar_arquivo", { perfil: preview.perfil, caminho: preview.caminho });
    } catch (e) {
      preview.diffs = [`erro: ${e}`];
    }
  }
  async function importFile() {
    const p = await call<string | null>("escolher_arquivo");
    if (!p) return;
    const j: any = await call("ler_arquivo", { caminho: p });
    const tipo = j.formato === "m30he-perfil/1" ? "perfil" : "backup";
    await openPreview({ nome: p.split("/").pop()!, caminho: p, tamanho: 0, criado: j.criado ?? j.exportado, titulo: j.nome ?? null }, tipo);
  }

  async function applyPreview() {
    if (!preview) return;
    try {
      if (preview.tipo === "perfil") {
        const j = await call("ler_arquivo", { caminho: preview.caminho });
        await edit({ op: "aplicar_perfil", perfil: j }, preview.perfil);
      } else {
        const perfis = preview.perfis.map((on, i) => (on ? i : -1)).filter((i) => i >= 0);
        const r: any = await call("restaurar", { caminho: preview.caminho, perfis });
        toast("ok", `Backup restaurado — ${r.bytes} byte(s) regravados e conferidos`, r.detalhes?.join(" · "));
      }
      preview = null;
      refresh();
    } catch (e) {
      toast("erro", "Não aplicou", String(e), 8000);
    }
  }

  async function backupNow() {
    const r: any = await call("backup", { tag: "manual" });
    toast("ok", "Backup completo salvo", r.caminho);
    refresh();
  }
  async function del(f: FileEntry) {
    if (!confirm(`Apagar ${f.nome}?`)) return;
    try {
      await call("excluir_arquivo", { caminho: f.caminho });
      refresh();
    } catch (e) {
      toast("erro", String(e));
    }
  }
  async function exportFile(p: number) {
    const r: any = await call("exportar_arquivo", { perfil: p, nome: app.nomes[p] });
    if (r) toast("ok", "Perfil exportado", r.caminho);
  }
  async function saveLib() {
    if (!saveName) return;
    const r: any = await call("salvar_na_biblioteca", { perfil: saveName.perfil, nome: saveName.nome });
    toast("ok", "Salvo na biblioteca", r.caminho);
    saveName = null;
    refresh();
  }
  async function doCopy(to: number) {
    if (copyFrom === null) return;
    try {
      await call("copiar_perfil", { de: copyFrom, para: to });
    } catch (e) {
      toast("erro", "Não copiou", String(e));
    }
    copyFrom = null;
  }

  async function guardToggle(on: boolean) {
    try {
      if (on && !guard?.definido) guard = await call("guardiao_definir");
      guard = await call("guardiao_ligar", { ligado: on });
      toast("ok", on ? "Guardião ligado" : "Guardião desligado", on ? "reaplica a referência sempre que o teclado conectar" : undefined);
    } catch (e) {
      toast("erro", "Guardião", String(e));
    }
  }
  async function guardDefine() {
    guard = await call("guardiao_definir");
    toast("ok", "Referência do guardião atualizada", "estado atual dos perfis 1–3");
  }
</script>

<div class="pf">
  <div class="profiles">
    {#each [0, 1, 2] as p}
      {@const v = app.views[p]}
      <div class="card prof" class:edit={app.editando === p}>
        <div class="row">
          <span class="pn">{p + 1}</span>
          <div class="grow">
            <h2>{app.nomes[p]}</h2>
            <span class="tiny muted">Fn+{"QWE"[p]}</span>
          </div>
          {#if app.ativo === p}<span class="chip ok">ativo</span>{/if}
        </div>
        {#if v?.inicializado}
          <div class="facts small">
            <div><span class="muted">Luz</span> {v.luz.efeito_nome} · {v.luz.brilho}%</div>
            {#each trigGroups(v).slice(0, 2) as g}<div><span class="muted">{g.keys.length} teclas</span> {g.desc}</div>{/each}
            <div><span class="muted">Remapeadas</span> {v.teclas.filter((k) => isRemapped(k, 0)).length} · <span class="muted">avançadas</span> {v.avancadas.length}</div>
          </div>
        {:else}
          <p class="small muted facts">Perfil vazio no teclado.</p>
        {/if}
        <div class="acts">
          <button class="btn sm" onclick={() => exportFile(p)} disabled={!v?.inicializado}><Download size={14} /> Exportar</button>
          <button class="btn sm" onclick={() => (saveName = { perfil: p, nome: app.nomes[p] })} disabled={!v?.inicializado}><BookmarkPlus size={14} /> Biblioteca</button>
          <button class="btn sm" onclick={() => (copyFrom = p)} disabled={!v?.inicializado}><Copy size={14} /> Copiar para…</button>
        </div>
      </div>
    {/each}
  </div>

  <div class="grid2 cols">
    <div class="col g16">
      <div class="card">
        <div class="card-title">
          <span class="icon"><BookmarkPlus size={18} /></span><h2>Biblioteca de perfis</h2>
          <button class="btn sm" onclick={importFile}><FolderOpen size={14} /> Abrir arquivo…</button>
        </div>
        <div class="list">
          {#each files?.perfis ?? [] as f}
            <div class="fi">
              <div class="grow">
                <b>{f.titulo ?? f.nome}</b>
                <div class="tiny muted">{f.criado ?? ""}{f.de_perfil ? ` · veio do perfil ${f.de_perfil}` : ""}</div>
              </div>
              <button class="btn sm" onclick={() => openPreview(f, "perfil")}><GitCompare size={14} /> Comparar e aplicar</button>
              <button class="btn sm ghost icon-only" onclick={() => del(f)} aria-label="apagar"><Trash2 size={14} /></button>
            </div>
          {:else}
            <p class="small muted">Salve um perfil com “Biblioteca” para guardar configurações (ex.: “Valorant”, “Digitação”) e aplicar quando quiser.</p>
          {/each}
        </div>
      </div>

      <div class="card">
        <div class="card-title">
          <span class="icon"><ShieldCheck size={18} /></span><h2>Guardião</h2>
          {#if guard?.ativo}<span class="chip ok">rodando</span>{:else}<span class="chip">parado</span>{/if}
        </div>
        <p class="small dim">Um serviço em segundo plano que, sempre que o teclado é conectado, confere a memória e regrava o que tiver mudado. Protege contra o “volta sozinho”.</p>
        <Toggle label="Ligar o guardião (inicia com o sistema)" value={!!guard?.habilitado} onchange={guardToggle} />
        <div class="row">
          <span class="small grow">{guard?.definido ? `Referência: ${guard.criado}` : "Sem referência definida"}</span>
          <button class="btn sm" onclick={guardDefine}><Save size={14} /> Usar o estado atual como referência</button>
        </div>
        {#if guard?.log?.length}
          <pre class="logbox mono">{guard.log.join("\n")}</pre>
        {/if}
      </div>
    </div>

    <div class="card">
      <div class="card-title">
        <span class="icon"><History size={18} /></span><h2>Backups completos</h2>
        <button class="btn sm primary" onclick={backupNow}><Save size={14} /> Fazer backup agora</button>
      </div>
      <p class="tiny muted">Cópias dos 4 perfis inteiros (bytes crus). O app faz um antes de restaurar, aplicar arquivos ou resetar. Pasta: <span class="mono">{files?.pasta}</span></p>
      <div class="timeline">
        {#each files?.backups ?? [] as f}
          {@const w = when(f)}
          <div class="ti">
            <span class="tdot" class:orig={f.nome.startsWith("original")}></span>
            <div class="grow">
              <b>{w.data}</b> <span class="small muted">{w.tag}</span>
            </div>
            <button class="btn sm" onclick={() => openPreview(f, "backup")}><RotateCcw size={14} /> Restaurar…</button>
            {#if !f.nome.startsWith("original")}
              <button class="btn sm ghost icon-only" onclick={() => del(f)} aria-label="apagar"><Trash2 size={14} /></button>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

{#if preview}
  <Modal title={preview.tipo === "perfil" ? `Aplicar “${preview.titulo}”` : `Restaurar backup ${preview.titulo}`} onclose={() => (preview = null)} width="720px">
    <div class="col g12">
      <div class="row">
        <span class="small">{preview.tipo === "perfil" ? "Aplicar no perfil:" : "Ver diferenças do perfil:"}</span>
        <div class="seg">
          {#each [0, 1, 2] as p}
            <button class:on={preview.perfil === p} onclick={() => { preview!.perfil = p; loadDiff(); }}>{p + 1}</button>
          {/each}
        </div>
      </div>
      {#if preview.tipo === "backup"}
        <div class="row small">
          Restaurar os perfis:
          {#each [0, 1, 2] as p}
            <label class="row ck"><input type="checkbox" bind:checked={preview.perfis[p]} /> {p + 1}</label>
          {/each}
        </div>
      {/if}
      <div class="label">O que muda no perfil {preview.perfil + 1}</div>
      <div class="diffs">
        {#if preview.diffs === null}
          <span class="muted small">comparando…</span>
        {:else if !preview.diffs.length}
          <span class="chip ok">Nada muda — o teclado já está igual</span>
        {:else}
          {#each preview.diffs as d}
            {@const m = d.match(/^(.*?): teclado=(.*) arquivo=(.*)$/)}
            {#if m}
              <div class="dr"><span class="grow">{m[1]}</span><span class="old">{m[2]}</span><span class="muted">→</span><span class="new">{m[3]}</span></div>
            {:else}
              <div class="dr"><span>{d}</span></div>
            {/if}
          {/each}
        {/if}
      </div>
      <p class="tiny muted">Dá para desfazer depois (Ctrl+Z) e um backup automático é salvo antes.</p>
    </div>
    {#snippet footer()}
      <button class="btn" onclick={() => (preview = null)}>Cancelar</button>
      <button class="btn primary" onclick={applyPreview} disabled={preview?.tipo === "backup" && !preview?.perfis.some((x) => x)}>{preview?.tipo === "perfil" ? `Aplicar no perfil ${(preview?.perfil ?? 0) + 1}` : "Restaurar"}</button>
    {/snippet}
  </Modal>
{/if}

{#if copyFrom !== null}
  <Modal title="Copiar o perfil {copyFrom + 1} para…" onclose={() => (copyFrom = null)}>
    <p class="small dim">Tudo do perfil {copyFrom + 1} (luz, curso, mapa, macros, avançadas) substitui o perfil escolhido. Dá para desfazer.</p>
    <div class="row copyto">
      {#each [0, 1, 2].filter((p) => p !== copyFrom) as p}
        <button class="btn" onclick={() => doCopy(p)}>Perfil {p + 1} — {app.nomes[p]}</button>
      {/each}
    </div>
  </Modal>
{/if}

{#if saveName}
  <Modal title="Salvar na biblioteca" onclose={() => (saveName = null)}>
    <div class="col g12">
      <label class="small" for="pname">Nome</label>
      <input id="pname" type="text" bind:value={saveName.nome} />
    </div>
    {#snippet footer()}
      <button class="btn" onclick={() => (saveName = null)}>Cancelar</button>
      <button class="btn primary" onclick={saveLib}>Salvar</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .pf {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .profiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 16px;
  }
  .prof {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .prof.edit {
    border-color: var(--accent);
  }
  .pn {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    background: var(--panel-3);
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 17px;
  }
  .prof.edit .pn {
    background: var(--accent);
  }
  .facts {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-height: 80px;
  }
  .acts {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .cols {
    align-items: start;
    gap: 20px;
  }
  .g16 {
    gap: 16px;
  }
  .g12 {
    gap: 12px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fi {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .logbox {
    margin: 10px 0 0;
    padding: 10px;
    background: var(--bg);
    border-radius: 8px;
    max-height: 150px;
    overflow: auto;
    color: var(--text-2);
    user-select: text;
    white-space: pre-wrap;
  }
  .timeline {
    display: flex;
    flex-direction: column;
    margin-top: 12px;
    max-height: 560px;
    overflow: auto;
  }
  .ti {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 4px;
    border-bottom: 1px solid var(--line);
  }
  .tdot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }
  .tdot.orig {
    background: var(--ok);
  }
  .diffs {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 340px;
    overflow: auto;
  }
  .dr {
    display: flex;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 8px;
    background: var(--bg-2);
    font-size: 13px;
  }
  .old {
    color: var(--danger);
    text-decoration: line-through;
  }
  .new {
    color: var(--ok);
    font-weight: 650;
  }
  .ck {
    gap: 4px;
  }
  .copyto {
    margin-top: 14px;
    flex-wrap: wrap;
  }
</style>
