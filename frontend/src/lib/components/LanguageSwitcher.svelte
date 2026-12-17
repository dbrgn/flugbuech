<!--
  @component
  Navbar dropdown to choose the UI language.
-->
<script lang="ts">
  import CountryFlag from '#lib/components/CountryFlag.svelte';
  import NavbarDropdown from '#lib/components/NavbarDropdown.svelte';
  import {
    changeLanguage,
    i18n,
    isLocale,
    LOCALE_NAMES,
    LOCALES,
    FALLBACK_LOCALE,
    type Locale,
  } from '#lib/i18n.ts';

  /**
   * Country whose flag represents the language. Esperanto uses the pseudo-country code "eo".
   */
  const FLAG_COUNTRY_CODES: {[L in Locale]: string} = {
    de: 'de',
    en: 'gb',
    eo: 'eo',
    es: 'es',
    fr: 'fr',
    it: 'it',
  };

  // Language names are intentionally not translated, so that users find their own language
  const options = LOCALES.map((locale) => ({value: locale, label: LOCALE_NAMES[locale]}));

  $: language = $i18n.language;
  $: selected = language !== undefined && isLocale(language) ? language : FALLBACK_LOCALE;
</script>

<NavbarDropdown
  label={$i18n.t('language.title', 'Language')}
  {options}
  {selected}
  onSelect={changeLanguage}
>
  {#snippet icon(locale: Locale)}
    <CountryFlag countryCode={FLAG_COUNTRY_CODES[locale]} />
  {/snippet}
</NavbarDropdown>
