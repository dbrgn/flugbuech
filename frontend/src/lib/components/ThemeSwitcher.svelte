<!--
  @component
  Navbar dropdown to choose between the light, dark and system theme.
-->
<script lang="ts">
  import NavbarDropdown from '#lib/components/NavbarDropdown.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {changeThemePreference, themePreference, type ThemePreference} from '#lib/theme.ts';

  const ICONS: {[P in ThemePreference]: `fa-${string}`} = {
    light: 'fa-sun',
    dark: 'fa-moon',
    system: 'fa-circle-half-stroke',
  };

  $: options = [
    {value: 'light', label: $i18n.t('theme.light', 'Light')},
    {value: 'dark', label: $i18n.t('theme.dark', 'Dark')},
    {value: 'system', label: $i18n.t('theme.system', 'System')},
  ] satisfies {value: ThemePreference; label: string}[];
</script>

<NavbarDropdown
  label={$i18n.t('theme.title', 'Theme')}
  {options}
  selected={$themePreference}
  onSelect={changeThemePreference}
>
  {#snippet icon(preference: ThemePreference)}
    <i class="fa-solid {ICONS[preference]}"></i>
  {/snippet}
</NavbarDropdown>
