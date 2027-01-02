<!--
  @component
  Shows the status of an import from XContest above the flight form.
-->
<script lang="ts">
  import {unreachable} from '#lib/assert.ts';
  import SubstitutableText from '#lib/components/SubstitutableText.svelte';
  import {i18n} from '#lib/i18n.ts';
  import type {XContestImport} from '#lib/xcontest-import.ts';

  import {resolve} from '$app/paths';

  interface Props {
    /** Either still loading, or the result of the import. */
    status: 'loading' | XContestImport['result'];
  }

  const {status}: Props = $props();
</script>

{#snippet reinstallHint()}
  <p class="mt-2">
    <SubstitutableText text={$i18n.t('flight.xcontest-import.reinstall')}>
      <a slot="1" href={resolve('flights/import/xcontest/')} let:text>{text}</a>
    </SubstitutableText>
  </p>
{/snippet}

<article
  class="message mt-5"
  class:is-info={status === 'loading'}
  class:is-success={status === 'complete'}
  class:is-warning={status === 'partial' || status === 'failed'}
  role="status"
  data-testid="xcontest-import-notice"
>
  <div class="message-body">
    {#if status === 'loading'}
      <i class="fa-solid fa-spinner fa-spin"></i>&ensp;{$i18n.t('flight.xcontest-import.loading')}
    {:else if status === 'complete'}
      <i class="fa-solid fa-circle-check"></i>&ensp;{$i18n.t('flight.xcontest-import.complete')}
    {:else if status === 'partial'}
      <i class="fa-solid fa-warning"></i>&ensp;{$i18n.t('flight.xcontest-import.partial')}
      {@render reinstallHint()}
    {:else if status === 'failed'}
      <i class="fa-solid fa-warning"></i>&ensp;{$i18n.t('flight.xcontest-import.failed')}
      {@render reinstallHint()}
    {:else}
      {unreachable(status)}
    {/if}
  </div>
</article>
