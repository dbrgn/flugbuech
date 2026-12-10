<!--
  @component
  Navbar dropdown to choose between the light, dark and system theme.
-->
<script lang="ts">
  import {i18n} from '#lib/i18n.ts';
  import {changeThemePreference, themePreference, type ThemePreference} from '#lib/theme.ts';

  let opened = false;
  let container: HTMLElement;

  $: options = [
    {
      value: 'light',
      label: $i18n.t('theme.light', 'Light'),
      icon: 'fa-sun',
    },
    {
      value: 'dark',
      label: $i18n.t('theme.dark', 'Dark'),
      icon: 'fa-moon',
    },
    {
      value: 'system',
      label: $i18n.t('theme.system', 'System'),
      icon: 'fa-circle-half-stroke',
    },
  ] satisfies {value: ThemePreference; label: string; icon: `fa-${string}`}[];

  $: current = options.find((option) => option.value === $themePreference) ?? options[2];

  function select(preference: ThemePreference): void {
    changeThemePreference(preference);
    opened = false;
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
    aria-label={$i18n.t('theme.title', 'Theme')}
    title={$i18n.t('theme.title', 'Theme')}
    on:click={() => (opened = !opened)}
  >
    <span class="icon"><i class="fa-solid {current.icon}"></i></span>
    <span class="is-hidden-desktop">{$i18n.t('theme.title', 'Theme')}</span>
  </button>
  <!-- Only rendered when opened: In the mobile menu, Bulma always shows dropdowns -->
  {#if opened}
    <div class="navbar-dropdown is-right">
      {#each options as option (option.value)}
        <button
          type="button"
          class="navbar-item"
          class:is-selected={option.value === $themePreference}
          aria-pressed={option.value === $themePreference}
          on:click={() => select(option.value)}
        >
          <span class="icon"><i class="fa-solid {option.icon}"></i></span>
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
