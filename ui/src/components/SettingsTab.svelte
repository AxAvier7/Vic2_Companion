<script lang="ts">
  import type { WarContext } from "../lib/types";
  import { isTauri } from "../lib/brief";
  import { settings } from "../lib/settings.svelte";
  import { startWatcher, stopWatcher, watcher } from "../lib/watcher.svelte";

  let { context }: { context: WarContext | null } = $props();

  const named = $derived(
    context
      ? Object.values(context.countries).filter((c) => c.name && c.name !== c.tag).length
      : 0,
  );
  const withFlag = $derived(
    context ? Object.values(context.countries).filter((c) => c.has_flag).length : 0,
  );

  async function pickDirectories(title: string): Promise<string[]> {
    if (!isTauri()) return [];
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: true, title });
      if (!picked) return [];
      return Array.isArray(picked) ? picked : [picked];
    } catch {
      return [];
    }
  }

  async function pickGameDir() {
    const picked = await pickDirectories("Elegir carpeta de instalación de Victoria II");
    if (picked[0]) settings.gameDir = picked[0];
  }

  async function addModDir() {
    const picked = await pickDirectories(
      "Elegir una o varias carpetas de mod (o la carpeta que los contiene)",
    );
    for (const path of picked) {
      if (path && !settings.modPaths.includes(path)) {
        settings.modPaths.push(path);
      }
    }
  }

  function addModPath() {
    settings.modPaths.push("");
  }

  function removeMod(index: number) {
    settings.modPaths.splice(index, 1);
  }

  function moveMod(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= settings.modPaths.length) return;
    const [moved] = settings.modPaths.splice(index, 1);
    settings.modPaths.splice(target, 0, moved);
  }

  function reset() {
    settings.gameDir = "";
    settings.modPaths = [];
  }

  async function pickSaveFolder() {
    const picked = await pickDirectories("Elegir carpeta de saves de Victoria II");
    if (picked[0]) settings.watchFolder = picked[0];
  }

  async function toggleWatch() {
    if (watcher.status.running) {
      await stopWatcher();
      return;
    }
    const folder = settings.watchFolder.trim();
    if (!folder) {
      watcher.error = "Elige una carpeta de saves para vigilar.";
      return;
    }
    if (await startWatcher(folder, settings.watchIntervalMs)) {
      settings.watchFolder = folder;
    }
  }

  function formatEventTime(ms: number): string {
    try {
      return new Date(ms).toLocaleTimeString("es-ES", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      });
    } catch {
      return "";
    }
  }
</script>

<div class="settings">
  <section class="panel">
    <h2>Juego base y mods</h2>
    <p class="muted intro">
      Estas rutas permiten leer los nombres localizados de países, su forma de gobierno y las
      banderas de los mods (incluidas las TGA). Se guardan en este equipo y se aplican al volver a
      leer el save.
    </p>

    <label for="game-dir">Carpeta de Victoria II (opcional)</label>
    <div class="path-row">
      <input
        id="game-dir"
        type="text"
        placeholder="C:\Program Files (x86)\Steam\steamapps\common\Victoria II"
        bind:value={settings.gameDir}
      />
      <button class="secondary" onclick={pickGameDir} disabled={!isTauri()}>Elegir…</button>
    </div>
    <p class="hint muted">
      Se usa como último recurso para localización y banderas. Si indicas un mod dentro de
      <code>&lt;juego&gt;\mod\&lt;mod&gt;</code>, la carpeta del juego se deduce automáticamente.
    </p>

    <span class="field-label">Mods (de mayor a menor prioridad)</span>
    {#each settings.modPaths as _path, i (i)}
      <div class="path-row">
        <span class="priority" title={`Prioridad ${i + 1}`}>{i + 1}</span>
        <input
          type="text"
          placeholder="D:\...\mod\GFM  (o la carpeta mod que contiene varios mods)"
          bind:value={settings.modPaths[i]}
          aria-label={`Ruta del mod ${i + 1}`}
        />
        <button
          class="secondary icon"
          onclick={() => moveMod(i, -1)}
          disabled={i === 0}
          title="Subir prioridad"
          aria-label="Subir prioridad"
        >
          ↑
        </button>
        <button
          class="secondary icon"
          onclick={() => moveMod(i, 1)}
          disabled={i === settings.modPaths.length - 1}
          title="Bajar prioridad"
          aria-label="Bajar prioridad"
        >
          ↓
        </button>
        <button
          class="secondary danger icon"
          onclick={() => removeMod(i)}
          title="Quitar"
          aria-label="Quitar mod"
        >
          ✕
        </button>
      </div>
    {/each}
    <div class="actions">
      <button class="secondary" onclick={addModDir} disabled={!isTauri()}>
        Añadir carpeta(s) de mod…
      </button>
      <button class="secondary" onclick={addModPath}>Añadir ruta manual</button>
      <button class="secondary" onclick={reset}>Restablecer</button>
    </div>
    <p class="hint muted">
      El orden de la lista es la prioridad: si dos mods definen el mismo nombre, bien o bandera,
      gana el de arriba; todos tienen prioridad sobre el juego base. Puedes seleccionar varias
      carpetas a la vez (o pegar rutas separadas por <code>;</code> en una fila). También se
      cargan las dependencias declaradas por el mod del save en su archivo <code>.mod</code>.
    </p>
    <p class="hint muted">
      El mod del save (según la carpeta que contiene <code>save games</code>) se detecta solo si
      está instalado en la carpeta del juego o en Documentos/Paradox Interactive/Victoria II/mod.
    </p>
  </section>

  <section class="panel">
    <h2>Historial y vigilancia de saves</h2>
    <p class="muted intro">
      El historial guarda un snapshot por save analizado (fecha de juego, PIB, población, precios
      y guerras) para comparar su evolución en la pestaña <strong>Historial</strong> y exportarla
      a JSON o CSV. La vigilancia detecta automáticamente los saves nuevos o modificados en una
      carpeta.
    </p>
    <label class="check">
      <input type="checkbox" bind:checked={settings.historyEnabled} />
      <span>Guardar automáticamente un snapshot de cada análisis en el historial</span>
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={settings.autoLoadOnChange} />
      <span>Recargar automáticamente el save cuando cambie en la carpeta vigilada</span>
    </label>

    <span class="field-label">Carpeta de saves (contiene los archivos .v2)</span>
    <div class="path-row">
      <input
        type="text"
        placeholder="C:\Users\...\Documents\Paradox Interactive\Victoria II\save games"
        bind:value={settings.watchFolder}
        aria-label="Carpeta de saves"
      />
      <button class="secondary" onclick={pickSaveFolder} disabled={!isTauri()}>Elegir…</button>
    </div>
    <div class="watch-row">
      <label class="inline">
        Cada
        <select
          bind:value={settings.watchIntervalMs}
          disabled={watcher.status.running}
          aria-label="Intervalo de comprobación"
        >
          <option value={1000}>1 s</option>
          <option value={2000}>2 s</option>
          <option value={5000}>5 s</option>
        </select>
      </label>
      <label class="check inline">
        <input type="checkbox" bind:checked={settings.watchAutoStart} />
        <span>Activar al abrir la app</span>
      </label>
      <button
        class={watcher.status.running ? "secondary danger" : "primary"}
        onclick={() => void toggleWatch()}
        disabled={watcher.busy || (!watcher.status.running && !settings.watchFolder.trim())}
      >
        {watcher.busy
          ? "…"
          : watcher.status.running
            ? "Detener vigilancia"
            : "Iniciar vigilancia"}
      </button>
    </div>
    <div class="watch-status" class:on={watcher.status.running}>
      <span class="dot"></span>
      {#if watcher.status.running}
        <span>
          Vigilando <code>{watcher.status.folder}</code> (cada {watcher.status.intervalMs / 1000} s)
        </span>
      {:else}
        <span class="muted">Vigilancia detenida.</span>
      {/if}
    </div>
    {#if watcher.status.lastEvent}
      <p class="hint muted">
        Último save detectado:
        <code title={watcher.status.lastEvent.path}>{watcher.status.lastEvent.path}</code> ·
        {formatEventTime(watcher.status.lastEvent.detectedAtMs)}
      </p>
    {/if}
    {#if watcher.error}
      <p class="warn">{watcher.error}</p>
    {/if}
    <p class="hint muted">
      El vigilante espera a que el archivo <code>.v2</code> esté estable antes de avisar, para no
      leer un save a medio escribir. Si la recarga automática está desactivada solo se muestra un
      aviso en la cabecera.
    </p>
  </section>

  {#if context}
    <section class="panel">
      <h2>Resultado de la última carga</h2>
      <dl class="facts">
        <div>
          <dt>Mods activos</dt>
          <dd>{context.mods.length > 0 ? context.mods.join(", ") : "Ninguno"}</dd>
        </div>
        <div>
          <dt>Mod detectado por el save</dt>
          <dd>{context.save_mod || "Ninguno (vanilla o ruta desconocida)"}</dd>
        </div>
        <div>
          <dt>Países con nombre localizado</dt>
          <dd>{named} de {Object.keys(context.countries).length}</dd>
        </div>
        <div>
          <dt>Países con bandera de mod/juego</dt>
          <dd>{withFlag} de {Object.keys(context.countries).length}</dd>
        </div>
      </dl>
      {#if context.save_mod && context.mods.length === 0 && !settings.gameDir && settings.modPaths.filter((p) => p.trim()).length === 0}
        <p class="warn">
          El save pertenece al mod <strong>{context.save_mod}</strong>, pero no se encontró su
          carpeta. Añade la ruta del mod para ver nombres y banderas correctos.
        </p>
      {/if}
    </section>
  {/if}

  <section class="panel">
    <h2>Créditos y atribuciones</h2>
    <p class="muted intro">
      Victoria II Companion forkifica, unifica y amplía dos herramientas originales de análisis de
      Victoria II:
    </p>
    <ul class="credits">
      <li>
        <strong>VickyWarAnalyzer</strong> — base del análisis de guerras, batallas, bajas y
        objetivos de guerra (con las mejoras de VickyWarAnalyzer-plus-Mods):
        <a
          href="https://github.com/TKasekamp/VickyWarAnalyzer"
          target="_blank"
          rel="noreferrer">github.com/TKasekamp/VickyWarAnalyzer</a
        >. Licencia MIT, © Tõnis Kasekamp.
      </li>
      <li>
        <strong>vic2_economy_analyzer</strong> — base del análisis económico, mercado mundial, PIB,
        población y productos:
        <a
          href="https://github.com/aekrylov/vic2_economy_analyzer"
          target="_blank"
          rel="noreferrer">github.com/aekrylov/vic2_economy_analyzer</a
        >. Licencia BSD, © Nashetovich y colaboradores.
      </li>
    </ul>
    <p class="hint muted">
      Este proyecto conserva ambas atribuciones y se distribuye bajo licencia
      <code>MIT OR BSD-3-Clause</code>.
    </p>
  </section>
</div>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    max-width: 900px;
  }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.85rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .panel h2 {
    margin: 0 0 0.2rem;
    font-size: 1rem;
  }
  .intro {
    margin: 0 0 0.4rem;
    font-size: 0.83rem;
  }
  label,
  .field-label {
    font-size: 0.8rem;
    color: var(--accent-2);
    margin-top: 0.35rem;
  }
  .path-row {
    display: flex;
    gap: 0.4rem;
    align-items: center;
  }
  .path-row input {
    flex: 1;
    font-size: 0.82rem;
  }
  .priority {
    display: grid;
    place-items: center;
    width: 1.35rem;
    height: 1.35rem;
    flex: none;
    border-radius: 50%;
    background: var(--panel-2);
    border: 1px solid var(--border);
    font-size: 0.72rem;
    color: var(--muted);
  }
  .icon {
    padding: 0.25rem 0.45rem;
    line-height: 1;
  }
  .hint {
    font-size: 0.76rem;
    margin: 0.1rem 0 0.35rem;
  }
  code {
    background: var(--panel-2);
    border-radius: 3px;
    padding: 0.05rem 0.25rem;
    font-size: 0.74rem;
  }
  .actions {
    display: flex;
    gap: 0.4rem;
    flex-wrap: wrap;
    margin-top: 0.25rem;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.5rem;
    margin: 0;
  }
  .facts div {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.6rem;
  }
  dt {
    font-size: 0.72rem;
    color: var(--muted);
  }
  dd {
    margin: 0.15rem 0 0;
    font-size: 0.85rem;
  }
  .warn {
    background: rgba(201, 162, 39, 0.12);
    border: 1px solid rgba(201, 162, 39, 0.4);
    border-radius: 6px;
    padding: 0.5rem 0.65rem;
    font-size: 0.82rem;
    margin: 0.4rem 0 0;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.83rem;
    margin-top: 0.15rem;
  }
  .check input {
    accent-color: var(--accent);
  }
  .check.inline {
    margin-top: 0;
    flex-direction: row;
  }
  .watch-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-top: 0.25rem;
  }
  .watch-row label.inline {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.82rem;
    color: var(--text);
    margin-top: 0;
  }
  .watch-row select {
    padding: 0.3rem 0.45rem;
    font-size: 0.8rem;
  }
  .watch-status {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.82rem;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.4rem 0.55rem;
    margin-top: 0.3rem;
    overflow-wrap: anywhere;
  }
  .dot {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--muted);
    flex: none;
  }
  .watch-status.on .dot {
    background: #7ec48a;
    box-shadow: 0 0 6px rgba(126, 196, 138, 0.7);
  }
  .credits {
    margin: 0.15rem 0;
    padding-left: 1.1rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    font-size: 0.82rem;
    line-height: 1.4;
  }
  .credits a {
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .credits a:hover {
    text-decoration: underline;
  }
</style>
