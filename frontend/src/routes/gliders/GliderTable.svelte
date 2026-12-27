<!--
  @component
  A titled table with either the current or the former gliders of the user.
-->
<script lang="ts">
  import {today} from '#lib/dates.ts';
  import {formatDuration} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';

  import {resolve} from '$app/paths';

  import NextInspection from './NextInspection.svelte';
  import type {Glider} from './api';
  import {getNextInspectionView} from './glider-events';

  export let title: string;
  export let gliders: Glider[];
  /** Former gliders have an end date, but no next inspection. */
  export let former: boolean;
  export let onDelete: (glider: Glider) => void;

  $: titleId = former ? 'former-gliders' : 'current-gliders';
</script>

<h3 class="title is-4" id={titleId}>{title}</h3>
<div class="table-container">
  <table class="table is-fullwidth is-striped is-hoverable" aria-labelledby={titleId}>
    <thead>
      <tr>
        <th>{$i18n.t('gliders.column--glider')}</th>
        <th>{$i18n.t('gliders.column--since')}</th>
        {#if former}
          <th>{$i18n.t('gliders.column--until')}</th>
        {/if}
        <th>{$i18n.t('gliders.column--flights')}</th>
        <th>{$i18n.t('gliders.column--hours')}</th>
        {#if !former}
          <th>{$i18n.t('gliders.column--next-inspection')}</th>
        {/if}
        <th>{$i18n.t('gliders.column--actions')}</th>
      </tr>
    </thead>
    <tbody>
      {#each gliders as glider (glider.id)}
        {@const inspection = getNextInspectionView(glider, $today)}
        <tr>
          <td>{glider.name}</td>
          <td>{glider.since ?? '-'}</td>
          {#if former}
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
          {#if !former}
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
                on:click={() => onDelete(glider)}
              >
                <i class="fa-solid fa-trash-alt"></i>
              </button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  table button {
    background-color: transparent;
    border: none;
    cursor: pointer;
  }

  table button:hover i {
    color: #c41e1e;
  }

  .next-inspection {
    white-space: nowrap;
  }
</style>
