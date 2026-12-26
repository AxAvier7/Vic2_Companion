<script lang="ts">
  import { t } from "../lib/i18n.svelte";

  let { onreset }: { onreset: () => void } = $props();
</script>

<button
  type="button"
  class="secondary"
  onclick={onreset}
  title={t("prefs.resetViewTitle")}
>
  {t("prefs.resetView")}
</button>
