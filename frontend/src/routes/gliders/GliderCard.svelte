<!--
  @component
  A glider with its usage and next inspection, for screens too narrow for the glider table.
-->
<script lang="ts">
  import type {Snippet} from 'svelte';

  import {formatDuration} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';

  import {resolve} from '$app/paths';

  import NextInspection from './NextInspection.svelte';
  import type {Glider} from './api';
  import type {NextInspectionView} from './glider-events';

  interface Props {
    /** The glider to show */
    glider: Glider;
    /** The next inspection, or undefined if there is none to show */
    inspection: NextInspectionView | undefined;
    /** The current local date (YYYY-MM-DD) */
    today: string;
    /** Links and buttons shown next to the name */
    actions: Snippet;
  }

  const {glider, inspection, today, actions}: Props = $props();

  /** The ownership period in one line, or undefined if no dates are known. */
  const ownership = $derived.by(() => {
    const {since, until} = glider;
    if (since !== undefined && until !== undefined) {
      return `${since} – ${until}`;
    }
    if (since !== undefined) {
      return $i18n.t('gliders.value--since', {date: since});
    }
    if (until !== undefined) {
      return $i18n.t('gliders.value--until', {date: until});
    }
    return undefined;
  });
</script>

<div class="card">
  <div class="header">
    <a class="name" href={resolve(`gliders/${glider.id}/`)}>{glider.name}</a>
    <div class="actions">{@render actions()}</div>
  </div>
  <div class="usage">
    <div>
      {$i18n.t('glider.value--flights', {count: glider.stats.flights})}
      {#if glider.stats.seconds > 0}
        · {formatDuration(glider.stats.seconds)}&nbsp;h
      {/if}
      {#if !glider.stats.secondsComplete}<sup>1</sup>{/if}
    </div>
    {#if ownership !== undefined}<div>{ownership}</div>{/if}
  </div>
  {#if inspection !== undefined}
    <div class="inspection">
      <div class="label">{$i18n.t('gliders.column--next-inspection')}</div>
      <div><NextInspection {inspection} {today} /></div>
    </div>
  {/if}
</div>

<style>
  .card {
    padding: 0.75rem 1rem;
    border: 1px solid var(--bulma-border);
    /* Bulma's shadow looks like a glow in dark mode */
    box-shadow: none;
  }

  .header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 0.5rem;
  }

  .name {
    padding-block: 0.35rem;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .actions {
    flex-shrink: 0;
    margin-right: -0.5rem;
    font-size: 1.25rem;
    white-space: nowrap;
  }

  /* Larger than the icons, to be easier to tap */
  .actions :global(:is(a, button)) {
    width: 2.25rem;
    height: 2.25rem;
  }

  .usage,
  .inspection {
    font-size: 0.875em;
  }

  .usage,
  .label {
    color: var(--bulma-text-weak);
  }

  .inspection {
    display: grid;
    grid-template-columns: 2fr 3fr;
    gap: 0.75rem;
    align-items: baseline;
    margin-top: 0.6rem;
    padding-top: 0.6rem;
    border-top: 1px solid var(--bulma-border-weak);
  }

  .inspection .label {
    margin: 0;
    font-size: inherit;
    font-weight: normal;
  }
</style>
