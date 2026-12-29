<script lang="ts">
  import {apiDelete, extractResponseError} from '#lib/api.ts';
  import {unreachable} from '#lib/assert.ts';
  import DialogModal from '#lib/components/DialogModal.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash} from '#lib/stores.ts';

  import {goto, refreshAll} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Data} from './+page';
  import GliderTable from './GliderTable.svelte';
  import type {Glider} from './api';

  export let data: Data;

  let flashes: Flashes;

  let gliderToDelete: Glider | undefined;
  let deleting = false;
  let deleteError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  function requestDelete(glider: Glider): void {
    gliderToDelete = glider;
  }

  async function deleteGlider(): Promise<void> {
    if (gliderToDelete === undefined) {
      return;
    }
    deleting = true;
    console.info(`Deleting glider with ID ${gliderToDelete.id}`);

    try {
      const response = await apiDelete(`/api/v1/gliders/${gliderToDelete.id}`);
      switch (response.status) {
        case 204:
          // Success
          addFlash({
            message: $i18n.t('gliders.prose--delete-success', {
              name: gliderToDelete.name,
            }),
            severity: 'success',
            icon: 'fa-trash-can',
          });
          goto(resolve('gliders/'));
          break;
        case 401:
          deleteError = {type: 'authentication'};
          break;
        default: {
          deleteError = {
            type: 'api-error',
            message: await extractResponseError(response),
          };
          break;
        }
      }
    } catch (error) {
      deleteError = {
        type: 'api-error',
        message: error instanceof Error ? error.message : String(error),
      };
      // Reloading the list while offline would hide the error and prevent a retry.
      return;
    } finally {
      deleting = false;
      gliderToDelete = undefined;
    }
    flashes.update(true);
    refreshAll();
  }
</script>

{#if deleteError?.type === 'authentication'}
  <MessageModal
    type="warning"
    title={$i18n.t('common.error--authentication-error')}
    message={$i18n.t('common.error--login-session-expired')}
    showClose={false}
  >
    <section slot="buttons">
      <a href={resolve('auth/login/')} class="button is-warning">{$i18n.t('navigation.login')}</a>
    </section>
  </MessageModal>
{:else if deleteError?.type === 'api-error'}
  <MessageModal
    type="error"
    title={$i18n.t('common.error--api-error')}
    message={$i18n.t('gliders.prose--delete-error', {message: deleteError.message})}
    showClose={true}
    on:closed={() => (deleteError = undefined)}
  />
{:else if deleteError !== undefined}
  {unreachable(deleteError)}
{:else if gliderToDelete !== undefined}
  <DialogModal
    title={$i18n.t('gliders.action--delete-glider')}
    message={`${$i18n.t('gliders.prose--delete-confirm', {
      name: gliderToDelete.name,
    })} ${$i18n.t('gliders.prose--delete-history-warning')}`}
    dialogClass="is-danger"
  >
    <section slot="buttons">
      <button class="button" disabled={deleting} on:click={() => (gliderToDelete = undefined)}>
        {$i18n.t('common.action--no-cancel')}
      </button>
      <button class="button is-danger" disabled={deleting} on:click={() => void deleteGlider()}>
        {$i18n.t('common.action--yes-delete')}
      </button>
    </section>
  </DialogModal>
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
