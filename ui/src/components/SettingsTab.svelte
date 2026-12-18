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

  async function pickDirectory(title: string): Promise<string | null> {
    if (!isTauri()) return null;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: false, title });
      return typeof picked === "string" ? picked : null;
    } catch {
      return null;
    }
  }

  async function pickGameDir() {
    const picked = await pickDirectory("Elegir carpeta de instalación de Victoria II");
    if (picked) settings.gameDir = picked;
  }

  async function addModDir() {
    const picked = await pickDirectory("Elegir carpeta de un mod (o la carpeta que los contiene)");
    if (picked && !settings.modPaths.includes(picked)) {
      settings.modPaths.push(picked);
    }
  }

  function addModPath() {
    settings.modPaths.push("");
  }

  function removeMod(index: number) {
    settings.modPaths.splice(index, 1);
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

    <span class="field-label">Mods</span>
    {#each settings.modPaths as _path, i}
      <div class="path-row">
        <input
          type="text"
          placeholder="D:\...\mod\GFM  (o la carpeta mod que contiene varios mods)"
          bind:value={settings.modPaths[i]}
        />
        <button class="secondary danger" onclick={() => removeMod(i)} title="Quitar">✕</button>
      </div>
    {/each}
    <div class="actions">
      <button class="secondary" onclick={addModDir} disabled={!isTauri()}>Añadir carpeta de mod…</button>
      <button class="secondary" onclick={addModPath}>Añadir ruta manual</button>
      <button class="secondary" onclick={reset}>Restablecer</button>
    </div>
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
  }
  .path-row input {
    flex: 1;
    font-size: 0.82rem;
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
