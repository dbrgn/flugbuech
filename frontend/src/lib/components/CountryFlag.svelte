<!-- @component
Render a country flag using the FlagMeister SVG library.

Additionally supports the pseudo-country code "eo" for the Esperanto flag, which FlagMeister
doesn't provide.
-->
<script lang="ts">
  /**
   * The two-letter country code.
   */
  export let countryCode: string;
</script>

{#if countryCode.toLowerCase() === 'eo'}
  <!-- Esperanto flag: Green field with a green star in a white canton -->
  <svg class="flag esperanto" viewBox="0 0 640 480" aria-hidden="true">
    <rect width="640" height="480" fill="#009900" />
    <rect width="240" height="240" fill="#fff" />
    <polygon
      points="120,24 142,90 211,90 155,131 176,198 120,157 64,198 85,131 29,90 98,90"
      fill="#009900"
    />
  </svg>
{:else}
  <!-- Custom elements from FlagMeister: E.g. <flag-ch></flag-ch> -->
  <svelte:element this={`flag-${countryCode.toLowerCase()}`} class="flag"></svelte:element>
{/if}

<style>
  .flag {
    display: inline-block;
  }

  .flag :global(img),
  .esperanto {
    width: 1em;
    height: 0.8em;
  }
</style>
