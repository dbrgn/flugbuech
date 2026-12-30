<!--
  @component
  A titled table with either the current or the former gliders of the user. Renders nothing if there
  are none. On mobile, the gliders are shown as cards instead, since the table would be too wide.
-->
<script lang="ts">
  import {today} from '#lib/dates.ts';
  import {formatDuration} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';

  import {resolve} from '$app/paths';

  import GliderCard from './GliderCard.svelte';
  import NextInspection from './NextInspection.svelte';
  import type {Glider} from './api';
  import {getNextInspectionView} from './glider-events';

  interface Props {
    /** All gliders of the user */
    gliders: Glider[];
    /** Which gliders to show. A glider with an "until" date is no longer owned, i.e. a former one. */
    filter: 'current' | 'former';
    /** Called when the user wants to delete a glider, before any confirmation */
    onDelete: (glider: Glider) => void;
  }

  const {gliders, filter, onDelete}: Props = $props();

  const filteredGliders = $derived(
    gliders.filter((glider) => (glider.until === undefined) === (filter === 'current')),
  );
  const titleId = $derived(`${filter}-gliders`);
</script>

{#snippet gliderActions(glider: Glider)}
  <a
    class="icon"
    title={$i18n.t('gliders.action--edit-glider')}
    aria-label={$i18n.t('gliders.action--edit-glider')}
    href={resolve(`gliders/${glider.id}/edit/`)}
    data-sveltekit-preload-data="tap"
  >
    <i class="fas fa-pen-square"></i>
  </a>
  {#if glider.stats.flights === 0}
    <button
      class="icon has-text-danger"
      title={$i18n.t('gliders.action--delete-glider')}
      aria-label={$i18n.t('gliders.action--delete-glider')}
      onclick={() => onDelete(glider)}
    >
      <i class="fa-solid fa-trash-alt"></i>
    </button>
  {/if}
{/snippet}

{#if filteredGliders.length > 0}
  <h3 class="title is-4" id={titleId}>
    {#if filter === 'current'}
      {$i18n.t('gliders.title--current-gliders')}
    {:else}
      {$i18n.t('gliders.title--former-gliders')}
    {/if}
  </h3>
  <div class="table-container is-hidden-mobile">
    <table class="table is-fullwidth is-striped is-hoverable" aria-labelledby={titleId}>
      <thead>
        <tr>
          <th>{$i18n.t('gliders.column--glider')}</th>
          <th>{$i18n.t('gliders.column--since')}</th>
          {#if filter === 'former'}
            <th>{$i18n.t('gliders.column--until')}</th>
          {/if}
          <th>{$i18n.t('gliders.column--flights')}</th>
          <th>{$i18n.t('gliders.column--hours')}</th>
          {#if filter === 'current'}
            <th>{$i18n.t('gliders.column--next-inspection')}</th>
          {/if}
          <th>{$i18n.t('gliders.column--actions')}</th>
        </tr>
      </thead>
      <tbody>
        {#each filteredGliders as glider (glider.id)}
          {@const inspection = getNextInspectionView(glider, $today)}
          <tr>
            <td><a href={resolve(`gliders/${glider.id}/`)}>{glider.name}</a></td>
            <td>{glider.since ?? '-'}</td>
            {#if filter === 'former'}
              <td>{glider.until ?? '-'}</td>
            {/if}
            <td>
              {#if glider.stats.flights > 0}{glider.stats.flights}{:else}-{/if}
            </td>
            <td>
              {#if glider.stats.seconds > 0}{formatDuration(
                  glider.stats.seconds,
                )}{:else}-{/if}{#if !glider.stats.secondsComplete}&nbsp;<sup>1</sup>{/if}
            </td>
            {#if filter === 'current'}
              <td class="next-inspection" data-status={inspection?.status}>
                {#if inspection === undefined}-{:else}
                  <NextInspection {inspection} today={$today} />
                {/if}
              </td>
            {/if}
            <td>
              <a
                class="icon"
                title={$i18n.t('gliders.action--view-glider')}
                aria-label={$i18n.t('gliders.action--view-glider')}
                href={resolve(`gliders/${glider.id}/`)}
              >
                <i class="fa-solid fa-eye"></i>
              </a>
              {@render gliderActions(glider)}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <ul class="cards is-hidden-tablet" aria-labelledby={titleId}>
    {#each filteredGliders as glider (glider.id)}
      <li>
        <GliderCard
          {glider}
          inspection={filter === 'current' ? getNextInspectionView(glider, $today) : undefined}
          today={$today}
        >
          {#snippet actions()}{@render gliderActions(glider)}{/snippet}
        </GliderCard>
      </li>
    {/each}
  </ul>
{/if}

<style>
  button {
    background-color: transparent;
    border: none;
    cursor: pointer;
  }

  button:hover i {
    color: #c41e1e;
  }

  .next-inspection {
    white-space: nowrap;
  }

  .cards {
    display: grid;
    gap: 0.75rem;
    margin-bottom: 1.5rem;
  }
</style>
