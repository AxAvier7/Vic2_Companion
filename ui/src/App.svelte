<script lang="ts">
  import type { SaveMetadata, War, WarReport } from "./lib/types";
  import { flagUrl, invoke, isTauri } from "./lib/brief";

  type Tab = "overview" | "wars" | "economy" | "settings";

  let tab: Tab = $state("overview");
  let savePath = $state("");
  let loading = $state(false);
  let error = $state("");
  let info = $state("");
  let metadata: SaveMetadata | null = $state(null);
  let wars: War[] = $state([]);
  let selectedWar: War | null = $state(null);
  let elapsedMs = $state(0);

  const activeWars = $derived(wars.filter((w) => w.active).length);
  const totalBattles = $derived(wars.reduce((n, w) => n + w.battles.length, 0));
  const totalLosses = $derived(
    wars.reduce((n, w) => n + w.battles.reduce((m, b) => m + b.total_losses, 0), 0),
  );

  async function loadSave() {
    error = "";
    info = "";
    if (!savePath.trim()) {
      error = "Introduce la ruta de un archivo .v2";
      return;
    }
    loading = true;
    try {
      if (!isTauri()) {
        error = "Backend Tauri no disponible: ejecuta la app con `npm run tauri dev` dentro de src-tauri.";
        return;
      }
      const report = await invoke<WarReport>("load_save", { path: savePath.trim() });
      metadata = report.metadata;
      wars = report.wars;
      selectedWar = null;
      info = `Cargado: ${wars.length} guerras`;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function pickFile() {
    if (!isTauri()) return;
    import("@tauri-apps/plugin-dialog")
      .then(({ open }) =>
        open({ multiple: false, filters: [{ name: "Victoria II Save", extensions: ["v2"] }] }),
      )
      .then((p) => {
        if (typeof p === "string") savePath = p;
      })
      .catch(() => {});
  }
</script>

<main>
  <header>
    <div class="brand">
      <span class="brand-mark">V2</span>
      <div>
        <h1>Victoria II Companion</h1>
        <p class="muted">Guerras + economía en un solo lugar</p>
      </div>
    </div>
    <div class="loader">
      <input type="text" bind:value={savePath} placeholder="Ruta al savegame (.v2)" />
      <button onclick={pickFile} title="Elegir archivo">…</button>
      <button class="primary" onclick={loadSave} disabled={loading}>
        {loading ? "Leyendo…" : "Leer save"}
      </button>
    </div>
  </header>

  {#if error}
    <div class="banner error">{error}</div>
  {/if}
  {#if info}
    <div class="banner">{info}</div>
  {/if}

  <nav>
    <button class:active={tab === "overview"} onclick={() => (tab = "overview")}>Resumen</button>
    <button class:active={tab === "wars"} onclick={() => (tab = "wars")}>Guerras</button>
    <button class:active={tab === "economy"} onclick={() => (tab = "economy")}>Economía</button>
    <button class:active={tab === "settings"} onclick={() => (tab = "settings")}>Ajustes</button>
  </nav>

  <section class="content">
    {#if tab === "overview"}
      {#if metadata}
        <div class="cards">
          <div class="card">
            <span class="muted">Fecha actual</span>
            <strong>{metadata.date}</strong>
          </div>
          <div class="card">
            <span class="muted">Inicio</span>
            <strong>{metadata.start_date}</strong>
          </div>
          <div class="card">
            <span class="muted">País jugador</span>
            <strong class="with-flag">
              <img src={flagUrl(metadata.player)} alt="" />
              {metadata.player}
            </strong>
          </div>
          <div class="card">
            <span class="muted">Guerras (activas)</span>
            <strong>{wars.length} ({activeWars})</strong>
          </div>
          <div class="card">
            <span class="muted">Batallas</span>
            <strong>{totalBattles}</strong>
          </div>
          <div class="card">
            <span class="muted">Bajas en batalla</span>
            <strong>{totalLosses.toLocaleString("es-ES")}</strong>
          </div>
        </div>
      {:else}
        <div class="empty">
          <h2>Sin savegame cargado</h2>
          <p class="muted">Selecciona un archivo de Victoria II y pulsa «Leer save».</p>
        </div>
      {/if}
    {:else if tab === "wars"}
      <div class="split">
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Guerra</th>
                <th>Atacante</th>
                <th>Defensor</th>
                <th>CB</th>
                <th>Inicio</th>
                <th>Fin</th>
                <th class="num">Batallas</th>
              </tr>
            </thead>
            <tbody>
              {#each wars as war}
                <tr
                  class:selected={selectedWar === war}
                  onclick={() => (selectedWar = war)}
                >
                  <td>
                    <span class="badge" class:active={war.active}>{war.active ? "Activa" : "Pasada"}</span>
                    {war.name}
                  </td>
                  <td>
                    <span class="tag"><img src={flagUrl(war.original_attacker)} alt="" />{war.original_attacker}</span>
                  </td>
                  <td>
                    <span class="tag"><img src={flagUrl(war.original_defender)} alt="" />{war.original_defender}</span>
                  </td>
                  <td>{war.casus_belli}</td>
                  <td>{war.start_date}</td>
                  <td>{war.end_date || "—"}</td>
                  <td class="num">{war.battles.length}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          {#if wars.length === 0}
            <p class="muted pad">Carga un savegame para ver sus guerras.</p>
          {/if}
        </div>
        {#if selectedWar}
          <aside class="detail">
            <h2>{selectedWar.name}</h2>
            <p class="muted">
              {selectedWar.original_attacker} vs {selectedWar.original_defender}
              · {selectedWar.start_date} → {selectedWar.end_date || "en curso"}
            </p>
            <h3>Participantes</h3>
            <ul class="participants">
              {#each selectedWar.joined_countries as c}
                <li>
                  <span class="tag"><img src={flagUrl(c.tag)} alt="" />{c.tag}</span>
                  <span class="muted">{c.side === "attacker" ? "Atacante" : "Defensor"}</span>
                  <span class="muted">{c.start_date} → {c.end_date || "…"}</span>
                </li>
              {/each}
            </ul>
            <h3>Batallas ({selectedWar.battles.length})</h3>
            {#each selectedWar.battles as b}
              <div class="battle">
                <div>
                  <strong>{b.name}</strong>
                  <span class="muted"> · {b.date} · {b.battle_type === "naval" ? "Naval" : "Terrestre"}</span>
                </div>
                <div class="muted">
                  {b.attacker.country} ({b.attacker.losses.toLocaleString("es-ES")}) vs
                  {b.defender.country} ({b.defender.losses.toLocaleString("es-ES")})
                  · total {b.total_losses.toLocaleString("es-ES")}
                </div>
              </div>
            {:else}
              <p class="muted">Sin batallas registradas.</p>
            {/each}
          </aside>
        {/if}
      </div>
    {:else if tab === "economy"}
      <div class="empty">
        <h2>Economía</h2>
        <p class="muted">
          Módulo en construcción (Fase 2): mercado mundial, países, productos, PIB y gráficas.
        </p>
      </div>
    {:else}
      <div class="empty">
        <h2>Ajustes</h2>
        <p class="muted">Detección del juego, mods y localización se unificarán en la Fase 1.</p>
      </div>
    {/if}
  </section>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 0.9rem 1.1rem 0;
    gap: 0.7rem;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }
  .brand-mark {
    display: grid;
    place-items: center;
    width: 2.4rem;
    height: 2.4rem;
    border-radius: 8px;
    background: var(--accent);
    color: #1a1600;
    font-weight: 800;
  }
  h1 {
    font-size: 1.15rem;
    margin: 0;
  }
  h2 {
    margin: 0 0 0.4rem;
    font-size: 1.1rem;
  }
  h3 {
    margin: 1rem 0 0.4rem;
    font-size: 0.9rem;
    color: var(--accent-2);
  }
  .brand p {
    margin: 0;
    font-size: 0.78rem;
  }
  .loader {
    display: flex;
    gap: 0.4rem;
    flex: 1;
    justify-content: flex-end;
    min-width: 320px;
  }
  .loader input {
    flex: 1;
    max-width: 520px;
  }
  .banner {
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.45rem 0.7rem;
    font-size: 0.85rem;
  }
  .banner.error {
    border-color: var(--danger);
    color: #ffb4a8;
  }
  nav {
    display: flex;
    gap: 0.25rem;
    border-bottom: 1px solid var(--border);
  }
  nav button {
    border: none;
    background: transparent;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    padding: 0.5rem 0.9rem;
    color: var(--muted);
  }
  nav button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-bottom: 1rem;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 0.6rem;
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.7rem 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .card strong {
    font-size: 1.1rem;
  }
  .with-flag {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .empty {
    display: grid;
    place-content: center;
    text-align: center;
    height: 60%;
    gap: 0.3rem;
  }
  .pad {
    padding: 0.8rem;
  }
  .split {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.8rem;
  }
  .split:has(.detail) {
    grid-template-columns: minmax(0, 1.3fr) minmax(320px, 0.9fr);
  }
  .table-wrap {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: auto;
    max-height: calc(100vh - 220px);
  }
  tr {
    cursor: pointer;
  }
  tr.selected {
    background: rgba(201, 162, 39, 0.14);
  }
  .badge {
    display: inline-block;
    font-size: 0.68rem;
    padding: 0.05rem 0.35rem;
    border-radius: 4px;
    margin-right: 0.35rem;
    background: var(--panel-2);
    color: var(--muted);
  }
  .badge.active {
    background: rgba(210, 106, 92, 0.25);
    color: #ffb4a8;
  }
  img {
    width: 20px;
    height: 13px;
    object-fit: cover;
    border-radius: 2px;
    vertical-align: middle;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
  }
  .detail {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.8rem 0.9rem;
    max-height: calc(100vh - 220px);
    overflow: auto;
  }
  .detail p {
    margin: 0;
    font-size: 0.82rem;
  }
  .participants {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.82rem;
  }
  .participants li {
    display: grid;
    grid-template-columns: 90px 80px 1fr;
    gap: 0.4rem;
    align-items: center;
  }
  .battle {
    border-top: 1px solid var(--border);
    padding: 0.45rem 0;
    font-size: 0.82rem;
  }
</style>
