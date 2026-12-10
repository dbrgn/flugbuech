<!--
  @component
  Navbar dropdown to choose one of several options, e.g. the theme or the language.

  The toggle button shows the icon of the selected option. On mobile, it additionally shows the
  label of the dropdown.
-->
<script lang="ts" generics="T extends string">
  import type {Snippet} from 'svelte';

  interface Option {
    readonly value: T;
    readonly label: string;
  }

  /**
   * Label of the dropdown, used as accessible name of the toggle button.
   */
  export let label: string;
  export let options: readonly Option[];
  export let selected: T;
  export let onSelect: (value: T) => void;
  /**
   * Renders the icon for an option value.
   */
  export let icon: Snippet<[T]>;

  let opened = false;
  let container: HTMLElement;

  /**
   * Media query matching Bulma's touch breakpoint, below which the navbar is collapsed into the
   * burger menu.
   */
  const MOBILE_MENU_MEDIA_QUERY = '(max-width: 1023px)';

  function select(value: T): void {
    onSelect(value);
    // On desktop, the dropdown overlays the page and is closed after selecting an option. In the
    // mobile menu, the options are part of the menu and stay open, so that the selection remains
    // visible.
    if (!window.matchMedia(MOBILE_MENU_MEDIA_QUERY).matches) {
      opened = false;
    }
  }

  function closeOnOutsideClick(event: MouseEvent): void {
    if (opened && !container.contains(event.target as Node)) {
      opened = false;
    }
  }

  function closeOnEscape(event: KeyboardEvent): void {
    if (opened && event.key === 'Escape') {
      opened = false;
    }
  }
</script>

<svelte:window on:click={closeOnOutsideClick} on:keydown={closeOnEscape} />

<div class="navbar-item has-dropdown" class:is-active={opened} bind:this={container}>
  <button
    type="button"
    class="navbar-link"
    aria-haspopup="true"
    aria-expanded={opened}
    aria-label={label}
    title={label}
    on:click={() => (opened = !opened)}
  >
    <span class="icon">{@render icon(selected)}</span>
    <span class="is-hidden-desktop">{label}</span>
  </button>
  <!-- Only rendered when opened: In the mobile menu, Bulma always shows dropdowns -->
  {#if opened}
    <div class="navbar-dropdown is-right">
      {#each options as option (option.value)}
        <button
          type="button"
          class="navbar-item"
          class:is-selected={option.value === selected}
          aria-pressed={option.value === selected}
          on:click={() => select(option.value)}
        >
          <span class="icon">{@render icon(option.value)}</span>
          <span>{option.label}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  button {
    border: none;
    font: inherit;
  }

  .navbar-link {
    gap: 0.25em;
  }

  /* Bulma only styles `a.navbar-item` as interactive, so apply the same rules to the buttons */
  .navbar-dropdown .navbar-item {
    display: flex;
    width: 100%;
    justify-content: flex-start;
    gap: 0.25em;
    padding-inline-end: 3rem;
    cursor: pointer;
  }

  .navbar-dropdown .navbar-item:hover,
  .navbar-dropdown .navbar-item:focus-visible {
    --bulma-navbar-item-background-l-delta: var(--bulma-navbar-item-hover-background-l-delta);
  }

  .navbar-dropdown .navbar-item:active {
    --bulma-navbar-item-background-l-delta: var(--bulma-navbar-item-active-background-l-delta);
  }

  .navbar-dropdown .navbar-item:not(.is-selected) {
    background-color: hsl(
      var(--bulma-navbar-dropdown-item-h),
      var(--bulma-navbar-dropdown-item-s),
      calc(
        var(--bulma-navbar-dropdown-item-background-l) + var(--bulma-navbar-item-background-l-delta)
      )
    );
    color: hsl(
      var(--bulma-navbar-dropdown-item-h),
      var(--bulma-navbar-dropdown-item-s),
      var(--bulma-navbar-dropdown-item-color-l)
    );
  }

  .navbar-dropdown .navbar-item.is-selected {
    background-color: hsl(
      var(--bulma-navbar-item-selected-h),
      var(--bulma-navbar-item-selected-s),
      var(--bulma-navbar-item-selected-background-l)
    );
    color: hsl(
      var(--bulma-navbar-item-selected-h),
      var(--bulma-navbar-item-selected-s),
      var(--bulma-navbar-item-selected-color-l)
    );
  }
</style>
