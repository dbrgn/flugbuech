<script lang="ts">
  import DeleteDialog from '#lib/components/DeleteDialog.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import {i18n} from '#lib/i18n.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Data} from './+page';
  import GliderTable from './GliderTable.svelte';
  import type {Glider} from './api';

  export let data: Data;

  let flashes: Flashes;

  let gliderToDelete: Glider | undefined;

  function requestDelete(glider: Glider): void {
    gliderToDelete = glider;
  }

  function onGliderDeleted(): void {
    goto(resolve('gliders/'));
    flashes.update(true);
  }
</script>

{#if gliderToDelete !== undefined}
  <DeleteDialog
    url={`/api/v1/gliders/${gliderToDelete.id}`}
    title={$i18n.t('gliders.action--delete-glider')}
    message={`${$i18n.t('gliders.prose--delete-confirm', {
      name: gliderToDelete.name,
    })} ${$i18n.t('gliders.prose--delete-history-warning')}`}
    successMessage={$i18n.t('gliders.prose--delete-success', {name: gliderToDelete.name})}
    errorMessage={(message) => $i18n.t('gliders.prose--delete-error', {message})}
    onDeleted={onGliderDeleted}
    onClose={() => (gliderToDelete = undefined)}
  />
{/if}

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li class="is-active">
      <a href={resolve('gliders/')} aria-current="page">{$i18n.t('navigation.gliders')}</a>
    </li>
  </ul>
</nav>

<Flashes bind:this={flashes} />

<h2 class="title is-2">{$i18n.t('gliders.title--your-gliders')}</h2>

<section>
  <p class="content">
    {$i18n.t('gliders.prose--glider-count', {count: data.gliders.length})}
  </p>
  <p class="content">
    <a href={resolve('gliders/add/')} class="button is-primary">
      {$i18n.t('gliders.action--add-glider')}
    </a>
  </p>
  <GliderTable gliders={data.gliders} filter="current" onDelete={requestDelete} />
  <GliderTable gliders={data.gliders} filter="former" onDelete={requestDelete} />
</section>

{#if data.gliders.some((glider) => !glider.stats.secondsComplete)}
  <p class="incomplete-warning">
    <small>
      <sup>1</sup>
      {$i18n.t('gliders.prose--warning-incomplete')}
    </small>
  </p>
{/if}

<style>
  .incomplete-warning {
    margin-top: 16px;
  }
</style>
