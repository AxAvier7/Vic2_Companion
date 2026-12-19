<script lang="ts">
  import {
    loadProductIcon,
    productIconEpoch,
    productIconSrc,
  } from "../lib/productIcons.svelte";

  let {
    name,
    color = "#8a93a3",
    big = false,
    title = "",
  }: { name: string; color?: string; big?: boolean; title?: string } = $props();

  let failed = $state(false);
  const src = $derived(name ? productIconSrc(name) : "");

  // Reset the error flag whenever the resolved source changes.
  $effect(() => {
    void src;
    failed = false;
  });

  $effect(() => {
    const currentName = name;
    // A new save/mod set resets the cache, so refetch even for the same good.
    void productIconEpoch();
    if (currentName) void loadProductIcon(currentName);
  });
</script>

{#if src && !failed}
  <img
    class="product-icon"
    class:big
    src={src}
    alt=""
    title={title || name}
    loading="lazy"
    onerror={() => (failed = true)}
  />
{:else}
  <span class="swatch" class:big style={`background:${color}`} title={title || name}></span>
{/if}

<style>
  .product-icon {
    width: 23px;
    height: 19px;
    object-fit: contain;
    display: inline-block;
    flex-shrink: 0;
    vertical-align: middle;
  }
  .product-icon.big {
    width: 30px;
    height: 25px;
  }
  .swatch {
    width: 11px;
    height: 11px;
    border-radius: 2px;
    border: 1px solid rgba(255, 255, 255, 0.25);
    display: inline-block;
    flex-shrink: 0;
  }
  .swatch.big {
    width: 16px;
    height: 16px;
  }
</style>
