<script lang="ts">
  import {apiDelete, extractResponseError} from '#lib/api.ts';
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

  // A glider with an "until" date is no longer owned
  $: currentGliders = data.gliders.filter((glider) => glider.until === undefined);
  $: formerGliders = data.gliders.filter((glider) => glider.until !== undefined);

  let flashes: Flashes;

  let gliderToDelete: Glider | undefined;
  let deleting = false;
  let deleteError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  function requestDelete(glider: Glider): void {
    gliderToDelete = glider;
  }

  async function deleteGlider(): Promise<void> {
    if (gliderToDelete !== undefined) {
      deleting = true;
      console.info(`Deleting glider with ID ${gliderToDelete.id}`);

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

      // Show flash message
      flashes.update(true);

      // Hide delete dialog
      gliderToDelete = undefined;
      deleting = false;

      // Reload data
      refreshAll();
    }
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
{:else if gliderToDelete !== undefined}
  <DialogModal
    title={$i18n.t('gliders.action--delete-glider')}
    message={`${$i18n.t('gliders.prose--delete-confirm', {
      name: gliderToDelete.name,
    })} ${$i18n.t('gliders.prose--delete-history-warning')}`}
    dialogClass="is-danger"
  >
    <section slot="buttons">
      <button class="button" on:click={() => (gliderToDelete = undefined)}>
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
  {#if currentGliders.length > 0}
    <GliderTable
      title={$i18n.t('gliders.title--current-gliders')}
      gliders={currentGliders}
      mode="current"
      onDelete={requestDelete}
    />
  {/if}
  {#if formerGliders.length > 0}
    <GliderTable
      title={$i18n.t('gliders.title--former-gliders')}
      gliders={formerGliders}
      mode="former"
      onDelete={requestDelete}
    />
  {/if}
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
