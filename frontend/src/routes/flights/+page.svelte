<script lang="ts">
  import CountryFlag from '#lib/components/CountryFlag.svelte';
  import DeleteDialog from '#lib/components/DeleteDialog.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import XContestSummary from '#lib/components/XContestSummary.svelte';
  import {flightName} from '#lib/flights.ts';
  import {formatDistance, formatDuration} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Data} from './+page';
  import type {FlightListItem} from './api';

  export let data: Data;

  let flashes: Flashes;

  let flightToDelete: FlightListItem | undefined;

  function flightListItemName(f: FlightListItem): string {
    return flightName(
      {
        ...f,
        launchAt: f.launchAt === undefined ? undefined : data.locations[f.launchAt]?.name,
        landingAt: f.landingAt === undefined ? undefined : data.locations[f.landingAt]?.name,
      },
      $i18n,
    );
  }

  function onFlightDeleted(): void {
    goto(resolve('flights/'));
    flashes.update(true);
  }
</script>

{#if flightToDelete !== undefined}
  <DeleteDialog
    url={`/api/v1/flights/${flightToDelete.id}/`}
    title={$i18n.t('flights.action--delete-flight')}
    message={$i18n.t('flights.prose--delete-confirm', {flight: flightListItemName(flightToDelete)})}
    successMessage={$i18n.t('flights.prose--delete-success', {
      flight: flightListItemName(flightToDelete),
    })}
    errorMessage={(message) => $i18n.t('flights.error--delete-error', {message})}
    onDeleted={onFlightDeleted}
    onClose={() => (flightToDelete = undefined)}
  />
{/if}

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li class="is-active">
      <a href={resolve('flights/')} aria-current="page">{$i18n.t('navigation.flights')}</a>
    </li>
  </ul>
</nav>

<Flashes bind:this={flashes} />

<h2 class="title is-2">{$i18n.t('flights.title--your-flights')}</h2>

<section>
  <p class="content">
    {$i18n.t('flights.prose--flight-log-count', {count: data.flights.length})}
  </p>

  <div
    class="is-flex is-flex-wrap-wrap is-justify-content-space-between is-align-items-flex-start is-gap-1 mb-5"
  >
    <span class="buttons mb-0">
      <a href={resolve('flights/add/')} class="button is-primary">
        {$i18n.t('flights.action--add-flight')}
      </a>
      <a href={resolve('flights/import/xcontest/')} class="button is-light">
        {$i18n.t('flights.action--import-xcontest')}
      </a>
    </span>
    <span class="buttons csv-buttons">
      <a href={resolve('flights/import/csv/')} class="button is-light">
        {$i18n.t('flights.action--import-csv')}
      </a>
      <a href="/api/v1/flights/export_csv" class="button is-light" rel="external">
        {$i18n.t('flights.action--export-csv')}
      </a>
    </span>
  </div>

  <div class="table-container">
    <table class="table is-fullwidth is-striped is-hoverable">
      <thead>
        <tr>
          <th>#</th>
          <th>{$i18n.t('flights.column--date')}</th>
          <th>{$i18n.t('flights.column--glider')}</th>
          <th>{$i18n.t('flights.column--launch')}</th>
          <th>{$i18n.t('flights.column--landing')}</th>
          <th>{$i18n.t('flights.column--duration')}</th>
          <th>{$i18n.t('flights.column--track-distance')}</th>
          <th>{$i18n.t('flights.column--xcontest')}</th>
          <th>{$i18n.t('flights.column--actions')}</th>
        </tr>
      </thead>
      <tbody>
        {#each data.flights as flight (flight.id)}
          {@const launchAt = flight.launchAt ? data.locations[flight.launchAt] : undefined}
          {@const landingAt = flight.landingAt ? data.locations[flight.landingAt] : undefined}
          <tr>
            <td class="no-wrap">{flight.number ?? '-'}</td>
            <td class="no-wrap">
              {flight.launchDate ?? '-'}
            </td>
            <td class="no-wrap">{flight.gliderName ?? '-'}</td>
            <td title={launchAt !== undefined ? `${launchAt.elevation} mASL` : ''}>
              {#if launchAt}
                <CountryFlag countryCode={launchAt.countryCode} />
                <a class="subtle-link" href={resolve(`locations/${launchAt.id}/`)}>
                  {launchAt.name}
                </a>{#if flight.hikeandfly}&nbsp;<i
                    class="fa-solid fa-hiking"
                    title="Hike &amp; Fly"
                  ></i>{/if}
              {:else}
                -
              {/if}
            </td>
            <td title={landingAt !== undefined ? `${landingAt.elevation} mASL` : ''}>
              {#if landingAt}
                <CountryFlag countryCode={landingAt.countryCode} />
                <a class="subtle-link" href={resolve(`locations/${landingAt.id}/`)}>
                  {landingAt.name}
                </a>
              {:else}
                -
              {/if}
            </td>
            <td class="no-wrap">
              {#if flight.durationSeconds}{formatDuration(flight.durationSeconds)}{:else}-{/if}
            </td>
            <td class="no-wrap">
              {#if flight.trackDistance}{formatDistance(flight.trackDistance)}{:else}-{/if}
            </td>
            <td class="no-wrap">
              <XContestSummary
                tracktype={flight.xcontestTracktype}
                distance={flight.xcontestDistance}
                url={flight.xcontestUrl}
                subtleLink={true}
              />
            </td>
            <td class="no-wrap">
              <a
                class="icon"
                title={$i18n.t('flights.action--view-flight')}
                aria-label={$i18n.t('flights.action--view-flight')}
                href={resolve(`flights/${flight.id}/`)}
              >
                <i class="fa-solid fa-eye"></i>
              </a>
              <a
                class="icon"
                title={$i18n.t('flights.action--edit-flight')}
                aria-label={$i18n.t('flights.action--edit-flight')}
                href={resolve(`flights/${flight.id}/edit/`)}
                data-sveltekit-preload-data="tap"
              >
                <i class="fa-solid fa-pen-square"></i>
              </a>
              <button
                class="icon has-text-danger"
                title={$i18n.t('flights.action--delete-flight')}
                aria-label={$i18n.t('flights.action--delete-flight')}
                on:click={() => (flightToDelete = flight)}
              >
                <i class="fa-solid fa-trash-alt"></i>
              </button>
              {#if flight.hasIgc}
                <a
                  class="icon"
                  title={$i18n.t('flights.action--download-igc')}
                  aria-label={$i18n.t('flights.action--download-igc')}
                  href="/api/v1/flights/{flight.id}/igc/"
                  rel="external"
                >
                  <i class="fa-solid fa-download"></i>
                </a>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  /* Same as Bulma's `are-small` modifier, but only on mobile */
  @media screen and (max-width: 768px) {
    .csv-buttons {
      --bulma-control-size: var(--bulma-size-small);
      --bulma-control-radius: var(--bulma-radius-small);
    }
  }

  table button {
    background-color: transparent;
    border: none;
    cursor: pointer;
  }

  table button:hover i {
    color: #c41e1e;
  }
</style>
