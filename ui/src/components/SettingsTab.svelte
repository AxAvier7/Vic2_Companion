<script lang="ts">
  import type { WarContext } from "../lib/types";
  import { isTauri } from "../lib/brief";
  import { settings } from "../lib/settings.svelte";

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
</style>
