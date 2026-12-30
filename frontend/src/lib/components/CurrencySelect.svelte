<!--
  @component
  A dropdown with all currencies known to the browser.
-->
<script lang="ts">
  import {currencyOptions} from '#lib/currency.ts';
  import {i18n} from '#lib/i18n.ts';

  interface Props {
    /** ID of the select element, e.g. for a label */
    id: string;
    /** ISO 4217 code, or undefined if none is selected */
    value: string | undefined;
    /** Whether to highlight the dropdown because of a validation error */
    invalid?: boolean;
    /** Accessible name, if there is no label element for this ID */
    ariaLabel?: string;
    /** Whether a selected currency can be cleared again */
    clearable?: boolean;
    /** Called when the user selects another currency */
    onSelect?: (currency: string | undefined) => void;
  }

  let {
    id,
    value = $bindable(),
    invalid = false,
    ariaLabel,
    clearable = true,
    onSelect,
  }: Props = $props();

  // Keep offering the initial currency after selecting another one, even if the browser doesn't
  // know it
  const initialValue = value;

  function select(currency: string | undefined): void {
    // Svelte also calls this when mounting the dropdown without a selected currency
    if (currency === value) {
      return;
    }
    value = currency;
    onSelect?.(currency);
  }

  const options = $derived(currencyOptions($i18n.language, initialValue));
</script>

<div class="select is-fullwidth" class:is-danger={invalid}>
  <select {id} aria-label={ariaLabel} aria-invalid={invalid} bind:value={() => value, select}>
    <option value={undefined} disabled={!clearable}>
      {$i18n.t('currency.placeholder--select')}
    </option>
    {#each options as { code, label } (code)}
      <option value={code}>{label}</option>
    {/each}
  </select>
</div>
