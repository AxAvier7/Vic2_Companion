import { settings, type Locale } from "./settings.svelte";

/**
 * Diccionario de referencia (español). El tipo `MessageKey` se deriva de aquí,
 * así que cualquier clave usada en la UI debe existir primero en este objeto.
 */
const es = {
  // Shell general (App.svelte)
  "app.tab.overview": "Resumen",
  "app.tab.wars": "Guerras",
  "app.tab.economy": "Economía",
  "app.tab.history": "Historial",
  "app.tab.evolution": "Evolución",
  "app.tab.settings": "Ajustes",
  "app.savePathPlaceholder": "Ruta al savegame (.v2)",
  "app.pickFile": "Elegir archivo",
  "app.readSave": "Leer save",
  "app.reading": "Leyendo…",
  "app.noPath": "Introduce la ruta de un archivo .v2",
  "app.noBackend":
    "Backend Tauri no disponible: ejecuta la app con `npm run tauri dev` o abre el ejecutable.",
  "app.loaded": "Cargado: {wars} guerras · {countries} países en {ms} ms",
  "app.loadedMods": " · mods: {mods}",
  "app.newSaveDetected": "Nuevo save detectado: {path} (recarga automática desactivada)",
  "app.noSaveTitle": "Sin savegame cargado",
  "app.noSaveBody":
    "Selecciona un archivo de Victoria II (.v2) y pulsa «Leer save». Si juegas con un mod, configura su carpeta en «Ajustes» para ver nombres y banderas correctos.",
  "app.warsTitle": "Guerras",
  "app.warsBody": "Carga un savegame para ver sus guerras, batallas y objetivos.",
  "app.economyLoadingTitle": "Analizando economía…",
  "app.economyLoadingBody":
    "Leyendo mercado mundial, países, fábricas, RGO y provincias del save.",
  "app.economyErrorTitle": "No se pudo analizar la economía",
  "app.retry": "Reintentar",
  "app.economyTitle": "Economía",
  "app.economyNotAnalyzed":
    "La economía aún no se ha analizado. Vuelve a pulsar «Leer save» para lanzar el análisis.",
  "app.analyzeEconomy": "Analizar economía",
  "app.economyBody":
    "Carga un savegame para ver el mercado mundial, países, productos, PIB y gráficas.",

  // Resumen
  "overview.date": "Fecha actual",
  "overview.startDate": "Inicio",
  "overview.playerCountry": "País jugador",
  "overview.warsActive": "Guerras (activas)",
  "overview.battles": "Batallas",
  "overview.battleLosses": "Bajas en batalla",
  "overview.countries": "Países detectados",
  "overview.activeMods": "Mods activos:",
  "overview.noModLocalisation": "Sin localisation de mod",
  "overview.saveFrom": "save de",
  "overview.activeWars": "Guerras activas",
  "overview.viewAll": "Ver todas →",
  "overview.noActiveWars": "No hay guerras activas en este save.",
  "overview.topLossWars": "Guerras con más bajas",
  "overview.noLossBattles": "Sin batallas con bajas registradas.",

  // Guerras
  "wars.searchPlaceholder": "Buscar guerra, país, CB…",
  "wars.searchAria": "Buscar guerras",
  "wars.filterAria": "Filtrar por estado",
  "wars.statusAll": "Todas",
  "wars.statusActive": "Activas",
  "wars.statusPast": "Pasadas",
  "wars.sortAria": "Ordenar",
  "wars.sortDateDesc": "Inicio más reciente",
  "wars.sortDateAsc": "Inicio más antiguo",
  "wars.sortLosses": "Más bajas",
  "wars.sortBattles": "Más batallas",
  "wars.sortName": "Nombre (A-Z)",
  "wars.count": "{shown} de {total}",
  "wars.colWar": "Guerra",
  "wars.attacker": "Atacante",
  "wars.defender": "Defensor",
  "wars.colCb": "CB",
  "wars.colStart": "Inicio",
  "wars.colEnd": "Fin",
  "wars.colBattles": "Batallas",
  "wars.colLosses": "Bajas",
  "wars.active": "Activa",
  "wars.past": "Pasada",
  "wars.noMatch": "Ninguna guerra coincide con el filtro.",
  "wars.ongoing": "en curso",
  "wars.lossAttackerLand": "Bajas atacante (tierra)",
  "wars.lossAttackerNaval": "Bajas atacante (naval)",
  "wars.lossDefenderLand": "Bajas defensor (tierra)",
  "wars.lossDefenderNaval": "Bajas defensor (naval)",
  "wars.totalLosses": "Bajas totales",
  "wars.participants": "Participantes",
  "wars.attackers": "Atacantes ({n})",
  "wars.defenders": "Defensores ({n})",
  "wars.noData": "Sin datos",
  "wars.warGoals": "Objetivos de guerra",
  "wars.originalCb": "CB original",
  "wars.province": "provincia {id}",
  "wars.fulfilled": "Cumplido",
  "wars.score": "puntuación {score} ({change})",
  "wars.noGoals": "Sin objetivos de guerra registrados.",
  "wars.battles": "Batallas ({n})",
  "wars.colDate": "Fecha",
  "wars.colBattle": "Batalla",
  "wars.colType": "Tipo",
  "wars.colResult": "Resultado",
  "wars.unnamed": "(sin nombre)",
  "wars.naval": "Naval",
  "wars.land": "Terrestre",
  "wars.attackerVictory": "Victoria atacante",
  "wars.defenderVictory": "Victoria defensor",
  "wars.attackerInBattle": "Atacante en batalla",
  "wars.defenderInBattle": "Defensor en batalla",
  "wars.roleInWar": "({role} en la guerra)",
  "wars.battleStats": "Líder: {leader} · Tropas: {troops} · Bajas: {losses}",
  "wars.noUnits": "Sin unidades registradas",
  "wars.noBattles": "Sin batallas registradas.",
  "wars.exportFullJson": "JSON completo",
  "wars.exportWarsCsv": "CSV de guerras",
  "wars.exportBattlesCsv": "CSV de batallas",
  "wars.exportCountriesCsv": "CSV de países",

  // Exportación (menú compartido)
  "export.button": "Exportar ▾",
  "export.exporting": "Exportando…",
  "export.title": "Exportar el análisis actual",
  "export.desktopOnly": "La exportación solo está disponible en la app de escritorio.",
  "export.done": "Exportado {path} ({size})",

  // Ajustes: idioma
  "settings.language.title": "Idioma",
  "settings.language.intro":
    "Elige el idioma de la interfaz. Los nombres de países, productos y demás datos del juego o del mod no se traducen.",
  "settings.language.label": "Idioma de la interfaz",
  "settings.language.hint": "El cambio se aplica al instante y se guarda en este equipo.",

  // Ajustes: juego base y mods
  "settings.game.title": "Juego base y mods",
  "settings.game.intro":
    "Estas rutas permiten leer los nombres localizados de países, su forma de gobierno y las banderas de los mods (incluidas las TGA). Se guardan en este equipo y se aplican al volver a leer el save.",
  "settings.game.dirLabel": "Carpeta de Victoria II (opcional)",
  "settings.game.pick": "Elegir…",
  "settings.game.dirHintBefore":
    "Se usa como último recurso para localización y banderas. Si indicas un mod dentro de",
  "settings.game.dirHintAfter": ", la carpeta del juego se deduce automáticamente.",
  "settings.game.modsLabel": "Mods (de mayor a menor prioridad)",
  "settings.game.priority": "Prioridad {n}",
  "settings.game.modPathAria": "Ruta del mod {n}",
  "settings.game.moveUp": "Subir prioridad",
  "settings.game.moveDown": "Bajar prioridad",
  "settings.game.remove": "Quitar",
  "settings.game.removeMod": "Quitar mod",
  "settings.game.addModDir": "Añadir carpeta(s) de mod…",
  "settings.game.addModPath": "Añadir ruta manual",
  "settings.game.reset": "Restablecer",
  "settings.game.orderHintBefore":
    "El orden de la lista es la prioridad: si dos mods definen el mismo nombre, bien o bandera, gana el de arriba; todos tienen prioridad sobre el juego base. Puedes seleccionar varias carpetas a la vez (o pegar rutas separadas por",
  "settings.game.orderHintMiddle":
    "en una fila). También se cargan las dependencias declaradas por el mod del save en su archivo",
  "settings.game.orderHintAfter": ".",
  "settings.game.detectHintBefore": "El mod del save (según la carpeta que contiene",
  "settings.game.detectHintAfter":
    ") se detecta solo si está instalado en la carpeta del juego o en Documentos/Paradox Interactive/Victoria II/mod.",
  "settings.game.pickGameTitle": "Elegir carpeta de instalación de Victoria II",
  "settings.game.pickModTitle":
    "Elegir una o varias carpetas de mod (o la carpeta que los contiene)",

  // Ajustes: historial y vigilancia
  "settings.history.title": "Historial y vigilancia de saves",
  "settings.history.introBefore":
    "El historial guarda un snapshot por save analizado (fecha de juego, PIB, población, precios y guerras) para comparar su evolución en la pestaña",
  "settings.history.introAfter":
    "y exportarla a JSON o CSV. La vigilancia detecta automáticamente los saves nuevos o modificados en una carpeta.",
  "settings.history.snapshotLabel":
    "Guardar automáticamente un snapshot de cada análisis en el historial",
  "settings.history.autoReloadLabel":
    "Recargar automáticamente el save cuando cambie en la carpeta vigilada",
  "settings.history.folderLabel": "Carpeta de saves (contiene los archivos .v2)",
  "settings.history.folderAria": "Carpeta de saves",
  "settings.history.pick": "Elegir…",
  "settings.history.pickTitle": "Elegir carpeta de saves de Victoria II",
  "settings.history.every": "Cada",
  "settings.history.intervalAria": "Intervalo de comprobación",
  "settings.history.autoStart": "Activar al abrir la app",
  "settings.history.start": "Iniciar vigilancia",
  "settings.history.stop": "Detener vigilancia",
  "settings.history.watchingBefore": "Vigilando",
  "settings.history.watchingAfter": "(cada {seconds} s)",
  "settings.history.stopped": "Vigilancia detenida.",
  "settings.history.lastDetected": "Último save detectado:",
  "settings.history.watcherHintBefore": "El vigilante espera a que el archivo",
  "settings.history.watcherHintAfter":
    "esté estable antes de avisar, para no leer un save a medio escribir. Si la recarga automática está desactivada solo se muestra un aviso en la cabecera.",
  "settings.history.noFolder": "Elige una carpeta de saves para vigilar.",

  // Ajustes: resultado de la última carga
  "settings.lastLoad.title": "Resultado de la última carga",
  "settings.lastLoad.activeMods": "Mods activos",
  "settings.lastLoad.none": "Ninguno",
  "settings.lastLoad.detectedMod": "Mod detectado por el save",
  "settings.lastLoad.noneVanilla": "Ninguno (vanilla o ruta desconocida)",
  "settings.lastLoad.named": "Países con nombre localizado",
  "settings.lastLoad.flags": "Países con bandera de mod/juego",
  "settings.lastLoad.of": "{value} de {total}",
  "settings.lastLoad.missingModBefore": "El save pertenece al mod",
  "settings.lastLoad.missingModAfter":
    ", pero no se encontró su carpeta. Añade la ruta del mod para ver nombres y banderas correctos.",

  // Ajustes: créditos
  "settings.credits.title": "Créditos y atribuciones",
  "settings.credits.intro":
    "Victoria II Companion integra y amplía dos proyectos originales de análisis de Victoria II:",
  "settings.credits.wars": "base del análisis de guerras, batallas, bajas y objetivos de guerra",
  "settings.credits.warsLicense": "Licencia MIT, © Tõnis Kasekamp.",
  "settings.credits.economy":
    "base del análisis económico, mercado mundial, PIB, población y productos",
  "settings.credits.economyLicense": "Licencia BSD, © Nashetovich y colaboradores.",
  "settings.credits.licenseBefore":
    "Este proyecto conserva ambas atribuciones y se distribuye bajo licencia",
  "settings.credits.licenseAfter": ".",
};

export type MessageKey = keyof typeof es;

/**
 * Diccionario inglés. `Record<MessageKey, string>` obliga a que exista la misma
 * clave que en español: si falta una traducción, falla `npm run check`.
 */
const en: Record<MessageKey, string> = {
  // General shell (App.svelte)
  "app.tab.overview": "Overview",
  "app.tab.wars": "Wars",
  "app.tab.economy": "Economy",
  "app.tab.history": "History",
  "app.tab.evolution": "Evolution",
  "app.tab.settings": "Settings",
  "app.savePathPlaceholder": "Path to savegame (.v2)",
  "app.pickFile": "Choose file",
  "app.readSave": "Load save",
  "app.reading": "Loading…",
  "app.noPath": "Enter the path to a .v2 file",
  "app.noBackend":
    "Tauri backend unavailable: run the app with `npm run tauri dev` or open the executable.",
  "app.loaded": "Loaded: {wars} wars · {countries} countries in {ms} ms",
  "app.loadedMods": " · mods: {mods}",
  "app.newSaveDetected": "New save detected: {path} (auto-reload disabled)",
  "app.noSaveTitle": "No savegame loaded",
  "app.noSaveBody":
    "Select a Victoria II file (.v2) and press “Load save”. If you play with a mod, set its folder in “Settings” to see correct names and flags.",
  "app.warsTitle": "Wars",
  "app.warsBody": "Load a savegame to see its wars, battles and war goals.",
  "app.economyLoadingTitle": "Analysing economy…",
  "app.economyLoadingBody":
    "Reading the world market, countries, factories, RGOs and provinces from the save.",
  "app.economyErrorTitle": "Could not analyse the economy",
  "app.retry": "Retry",
  "app.economyTitle": "Economy",
  "app.economyNotAnalyzed":
    "The economy has not been analysed yet. Press “Load save” again to start the analysis.",
  "app.analyzeEconomy": "Analyse economy",
  "app.economyBody":
    "Load a savegame to see the world market, countries, goods, GDP and charts.",

  // Overview
  "overview.date": "Current date",
  "overview.startDate": "Start",
  "overview.playerCountry": "Player country",
  "overview.warsActive": "Wars (active)",
  "overview.battles": "Battles",
  "overview.battleLosses": "Battle casualties",
  "overview.countries": "Countries detected",
  "overview.activeMods": "Active mods:",
  "overview.noModLocalisation": "No mod localisation",
  "overview.saveFrom": "save from",
  "overview.activeWars": "Active wars",
  "overview.viewAll": "View all →",
  "overview.noActiveWars": "No active wars in this save.",
  "overview.topLossWars": "Wars with most casualties",
  "overview.noLossBattles": "No battles with recorded casualties.",

  // Wars
  "wars.searchPlaceholder": "Search war, country, CB…",
  "wars.searchAria": "Search wars",
  "wars.filterAria": "Filter by status",
  "wars.statusAll": "All",
  "wars.statusActive": "Active",
  "wars.statusPast": "Past",
  "wars.sortAria": "Sort",
  "wars.sortDateDesc": "Newest start",
  "wars.sortDateAsc": "Oldest start",
  "wars.sortLosses": "Most casualties",
  "wars.sortBattles": "Most battles",
  "wars.sortName": "Name (A-Z)",
  "wars.count": "{shown} of {total}",
  "wars.colWar": "War",
  "wars.attacker": "Attacker",
  "wars.defender": "Defender",
  "wars.colCb": "CB",
  "wars.colStart": "Start",
  "wars.colEnd": "End",
  "wars.colBattles": "Battles",
  "wars.colLosses": "Casualties",
  "wars.active": "Active",
  "wars.past": "Past",
  "wars.noMatch": "No war matches the filter.",
  "wars.ongoing": "ongoing",
  "wars.lossAttackerLand": "Attacker casualties (land)",
  "wars.lossAttackerNaval": "Attacker casualties (naval)",
  "wars.lossDefenderLand": "Defender casualties (land)",
  "wars.lossDefenderNaval": "Defender casualties (naval)",
  "wars.totalLosses": "Total casualties",
  "wars.participants": "Participants",
  "wars.attackers": "Attackers ({n})",
  "wars.defenders": "Defenders ({n})",
  "wars.noData": "No data",
  "wars.warGoals": "War goals",
  "wars.originalCb": "Original CB",
  "wars.province": "province {id}",
  "wars.fulfilled": "Fulfilled",
  "wars.score": "score {score} ({change})",
  "wars.noGoals": "No war goals recorded.",
  "wars.battles": "Battles ({n})",
  "wars.colDate": "Date",
  "wars.colBattle": "Battle",
  "wars.colType": "Type",
  "wars.colResult": "Result",
  "wars.unnamed": "(unnamed)",
  "wars.naval": "Naval",
  "wars.land": "Land",
  "wars.attackerVictory": "Attacker victory",
  "wars.defenderVictory": "Defender victory",
  "wars.attackerInBattle": "Attacker in battle",
  "wars.defenderInBattle": "Defender in battle",
  "wars.roleInWar": "({role} in the war)",
  "wars.battleStats": "Leader: {leader} · Troops: {troops} · Casualties: {losses}",
  "wars.noUnits": "No units recorded",
  "wars.noBattles": "No battles recorded.",
  "wars.exportFullJson": "Full JSON",
  "wars.exportWarsCsv": "Wars CSV",
  "wars.exportBattlesCsv": "Battles CSV",
  "wars.exportCountriesCsv": "Countries CSV",

  // Export (shared menu)
  "export.button": "Export ▾",
  "export.exporting": "Exporting…",
  "export.title": "Export the current analysis",
  "export.desktopOnly": "Export is only available in the desktop app.",
  "export.done": "Exported {path} ({size})",

  // Settings: language
  "settings.language.title": "Language",
  "settings.language.intro":
    "Choose the interface language. Country names, goods and other game or mod data are not translated.",
  "settings.language.label": "Interface language",
  "settings.language.hint": "The change applies immediately and is saved on this computer.",

  // Settings: base game and mods
  "settings.game.title": "Base game and mods",
  "settings.game.intro":
    "These paths are used to read localised country names, their government form and mod flags (including TGAs). They are saved on this computer and applied the next time the save is loaded.",
  "settings.game.dirLabel": "Victoria II folder (optional)",
  "settings.game.pick": "Choose…",
  "settings.game.dirHintBefore":
    "Used as a last resort for localisation and flags. If you point to a mod inside",
  "settings.game.dirHintAfter": ", the game folder is inferred automatically.",
  "settings.game.modsLabel": "Mods (highest to lowest priority)",
  "settings.game.priority": "Priority {n}",
  "settings.game.modPathAria": "Mod path {n}",
  "settings.game.moveUp": "Move up",
  "settings.game.moveDown": "Move down",
  "settings.game.remove": "Remove",
  "settings.game.removeMod": "Remove mod",
  "settings.game.addModDir": "Add mod folder(s)…",
  "settings.game.addModPath": "Add path manually",
  "settings.game.reset": "Reset",
  "settings.game.orderHintBefore":
    "The list order is the priority: if two mods define the same name, good or flag, the top one wins; all of them take priority over the base game. You can select several folders at once (or paste paths separated by",
  "settings.game.orderHintMiddle":
    "in one row). Dependencies declared by the save's mod in its",
  "settings.game.orderHintAfter": " file are also loaded.",
  "settings.game.detectHintBefore": "The save's mod (based on the folder containing",
  "settings.game.detectHintAfter":
    ") is only detected if it is installed in the game folder or in Documents/Paradox Interactive/Victoria II/mod.",
  "settings.game.pickGameTitle": "Choose the Victoria II installation folder",
  "settings.game.pickModTitle": "Choose one or more mod folders (or the folder that contains them)",

  // Settings: history and save watching
  "settings.history.title": "History and save watching",
  "settings.history.introBefore":
    "History stores one snapshot per analysed save (game date, GDP, population, prices and wars) to compare its evolution in the",
  "settings.history.introAfter":
    "tab and export it to JSON or CSV. The watcher automatically detects new or modified saves in a folder.",
  "settings.history.snapshotLabel": "Automatically store a snapshot of every analysis in history",
  "settings.history.autoReloadLabel":
    "Automatically reload the save when it changes in the watched folder",
  "settings.history.folderLabel": "Saves folder (contains the .v2 files)",
  "settings.history.folderAria": "Saves folder",
  "settings.history.pick": "Choose…",
  "settings.history.pickTitle": "Choose the Victoria II saves folder",
  "settings.history.every": "Every",
  "settings.history.intervalAria": "Check interval",
  "settings.history.autoStart": "Enable when the app opens",
  "settings.history.start": "Start watching",
  "settings.history.stop": "Stop watching",
  "settings.history.watchingBefore": "Watching",
  "settings.history.watchingAfter": "(every {seconds} s)",
  "settings.history.stopped": "Watching stopped.",
  "settings.history.lastDetected": "Last save detected:",
  "settings.history.watcherHintBefore": "The watcher waits until the file",
  "settings.history.watcherHintAfter":
    "is stable before notifying, so it does not read a half-written save. If auto-reload is disabled, only a notice is shown in the header.",
  "settings.history.noFolder": "Choose a saves folder to watch.",

  // Settings: last load result
  "settings.lastLoad.title": "Last load result",
  "settings.lastLoad.activeMods": "Active mods",
  "settings.lastLoad.none": "None",
  "settings.lastLoad.detectedMod": "Mod detected from the save",
  "settings.lastLoad.noneVanilla": "None (vanilla or unknown path)",
  "settings.lastLoad.named": "Countries with localised names",
  "settings.lastLoad.flags": "Countries with mod/game flags",
  "settings.lastLoad.of": "{value} of {total}",
  "settings.lastLoad.missingModBefore": "The save belongs to mod",
  "settings.lastLoad.missingModAfter":
    ", but its folder was not found. Add the mod path to see correct names and flags.",

  // Settings: credits
  "settings.credits.title": "Credits and attributions",
  "settings.credits.intro":
    "Victoria II Companion integrates and extends two original Victoria II analysis projects:",
  "settings.credits.wars": "base for war, battle, casualty and war goal analysis",
  "settings.credits.warsLicense": "MIT licence, © Tõnis Kasekamp.",
  "settings.credits.economy":
    "base for economic analysis, world market, GDP, population and goods",
  "settings.credits.economyLicense": "BSD licence, © Nashetovich and contributors.",
  "settings.credits.licenseBefore":
    "This project keeps both attributions and is distributed under the",
  "settings.credits.licenseAfter": " licence.",
};

const messages: Record<Locale, Record<MessageKey, string>> = { es, en };

/**
 * Traduce una clave al idioma activo. Es reactivo: lee `settings.language`, así
 * que las plantillas de Svelte se actualizan al cambiar el idioma en Ajustes.
 */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  const dict = messages[settings.language] ?? es;
  let text = dict[key] ?? es[key];
  if (params) {
    for (const [name, value] of Object.entries(params)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
}

/** Etiqueta BCP 47 para formatear fechas y números según el idioma activo. */
export function localeTag(): string {
  return settings.language === "en" ? "en-GB" : "es-ES";
}

export const LOCALES: { value: Locale; label: string }[] = [
  { value: "es", label: "Español" },
  { value: "en", label: "English" },
];
