<!-- @component
Render a XContest flight summary, with icon, distance and link.
-->
<script lang="ts">
  import {formatDistance} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';
  import type {f64} from '#lib/number-types.ts';
  import {tracktypeName, type XContestTracktype} from '#lib/xcontest.ts';

  import XContestTracktypeIcon from './XContestTracktypeIcon.svelte';

  /**
   * The track type.
   */
  export let tracktype: XContestTracktype | undefined;

  /**
   * The flight distance in km.
   */
  export let distance: f64 | undefined;

  /**
   * The XContest URL.
   */
  export let url: string | undefined;

  /**
   * Whether to format the link to XContest in subtle colors.
   */
  export let subtleLink = false;
</script>

{#if tracktype === undefined && distance === undefined && url === undefined}
  -
{:else if url}
  <a class:subtle-link={subtleLink} href={url} rel="external">
    {#if tracktype}
      <XContestTracktypeIcon {tracktype} />
    {/if}
    {#if distance}
      {formatDistance(distance)}
    {:else if tracktype}
      {tracktypeName(tracktype)}
    {:else}
      {$i18n.t('common.flight')}
    {/if}
  </a>
{:else}
  {#if tracktype}
    <XContestTracktypeIcon {tracktype} />
  {/if}
  {#if distance}
    {formatDistance(distance)}
  {:else if tracktype}
    {tracktypeName(tracktype)}
  {:else}
    {$i18n.t('common.flight')}
  {/if}
{/if}
