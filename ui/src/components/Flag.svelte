<script lang="ts">
  import { flagSrc, loadFlag } from "../lib/flags.svelte";

  let { tag, width = 21 }: { tag: string; width?: number } = $props();

  const TRANSPARENT =
    "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

  let failed = $state(false);
  const src = $derived(tag ? flagSrc(tag) : "");

  // Reset the error flag whenever the resolved source changes (for example
  // when a mod flag arrives after the bundled fallback failed to load).
  $effect(() => {
    void src;
    failed = false;
  });

  $effect(() => {
    if (tag) void loadFlag(tag);
  });
</script>

<img
  class="flag"
  style={`width:${width}px`}
  src={!tag || failed ? TRANSPARENT : src}
  alt=""
  title={tag}
  loading="lazy"
  onerror={() => (failed = true)}
/>
