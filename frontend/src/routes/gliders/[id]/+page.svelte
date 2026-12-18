<script lang="ts">
  import {apiDelete, extractResponseError} from '#lib/api.ts';
  import DialogModal from '#lib/components/DialogModal.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash} from '#lib/stores.ts';

  import {refreshAll} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {GliderEvent} from '../api';
  import {flightReferenceName, gliderEventTypeLabel} from '../glider-events';

  import type {Data} from './+page';

  export let data: Data;

  let flashes: Flashes;
  let eventToDelete: GliderEvent | undefined;
  let deleting = false;
  let deleteError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  async function deleteEvent(): Promise<void> {
    if (eventToDelete === undefined) {
      return;
    }
    deleting = true;
    const response = await apiDelete(
      `/api/v1/gliders/${data.glider.id}/events/${eventToDelete.id}`,
    );
    switch (response.status) {
      case 204:
        addFlash({
          message: $i18n.t('gliderEvent.prose--delete-success'),
          severity: 'success',
          icon: 'fa-trash-can',
        });
        break;
      case 401:
        deleteError = {type: 'authentication'};
        break;
      default:
        deleteError = {
          type: 'api-error',
          message: await extractResponseError(response),
        };
        break;
    }
    flashes.update(true);
    eventToDelete = undefined;
    deleting = false;
    await refreshAll();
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
    message={$i18n.t('gliderEvent.prose--delete-error', {message: deleteError.message})}
    showClose={true}
    on:closed={() => (deleteError = undefined)}
  />
{:else if eventToDelete !== undefined}
  <DialogModal
    title={$i18n.t('gliderEvent.action--delete-event')}
    message={$i18n.t('gliderEvent.prose--delete-confirm', {
      date: eventToDelete.eventDate,
    })}
    dialogClass="is-danger"
  >
    <section slot="buttons">
      <button class="button" on:click={() => (eventToDelete = undefined)}>
        {$i18n.t('common.action--no-cancel')}
      </button>
      <button class="button is-danger" disabled={deleting} on:click={() => void deleteEvent()}>
        {$i18n.t('common.action--yes-delete')}
      </button>
    </section>
  </DialogModal>
{/if}

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('gliders/')}>{$i18n.t('navigation.gliders')}</a></li>
    <li class="is-active">
      <a href={resolve(`gliders/${data.glider.id}/`)} aria-current="page">
        {data.glider.manufacturer}
        {data.glider.model}
      </a>
    </li>
  </ul>
</nav>

<Flashes bind:this={flashes} />

<h2 class="title is-2">{data.glider.manufacturer} {data.glider.model}</h2>
<p class="subtitle">{$i18n.t('gliderEvent.title--history')}</p>
<p class="content">
  <a class="button is-primary" href={resolve(`gliders/${data.glider.id}/events/add/`)}>
    {$i18n.t('gliderEvent.title--add-event')}
  </a>
</p>

{#if data.events.length === 0}
  <p class="content">{$i18n.t('gliderEvent.prose--empty')}</p>
{:else}
  <div class="event-list">
    {#each data.events as event (event.id)}
      <article class="box glider-event" data-event-id={event.id}>
        <div class="event-heading">
          <div>
            <h3 class="title is-4">{gliderEventTypeLabel(event.eventType, $i18n)}</h3>
            <p class="subtitle is-6">{event.eventDate}</p>
          </div>
          <div class="event-actions">
            <a
              class="icon"
              title={$i18n.t('gliderEvent.action--edit-event')}
              aria-label={$i18n.t('gliderEvent.action--edit-event')}
              href={resolve(`gliders/${data.glider.id}/events/${event.id}/edit/`)}
            >
              <i class="fas fa-pen-square"></i>
            </a>
            <button
              class="icon has-text-danger"
              title={$i18n.t('gliderEvent.action--delete-event')}
              aria-label={$i18n.t('gliderEvent.action--delete-event')}
              on:click={() => (eventToDelete = event)}
            >
              <i class="fa-solid fa-trash-alt"></i>
            </button>
          </div>
        </div>

        {#if event.eventType === 'professional_inspection'}
          <p class="professional-note">
            <small>{$i18n.t('gliderEvent.hint--professional-inspection')}</small>
          </p>
          {#if event.countsForNextInspection}
            <span class="tag is-info">
              {$i18n.t('gliderEvent.prose--counts-for-next-inspection')}
            </span>
          {/if}
        {/if}

        <dl class="event-details">
          {#if event.performedBy !== undefined}
            <dt>{$i18n.t('gliderEvent.title--performed-by')}</dt>
            <dd>{event.performedBy}</dd>
          {/if}
          {#if event.cost !== undefined}
            <dt>{$i18n.t('gliderEvent.title--cost')}</dt>
            <dd>{event.cost}</dd>
          {/if}
          {#if event.flight !== undefined}
            <dt>{$i18n.t('gliderEvent.title--flight')}</dt>
            <dd>
              <a href={resolve(`flights/${event.flight.id}/`)}>
                {flightReferenceName(event.flight, $i18n)}
              </a>
            </dd>
          {/if}
          {#if event.nextInspectionMonths !== undefined || event.nextInspectionHours !== undefined}
            <dt>{$i18n.t('gliderEvent.title--next-inspection')}</dt>
            <dd>
              {#if event.nextInspectionMonths !== undefined}
                <div>
                  {$i18n.t('gliderEvent.title--months-until-next')}:
                  {$i18n.t('gliderEvent.value--months', {count: event.nextInspectionMonths})}
                </div>
              {/if}
              {#if event.nextInspectionHours !== undefined}
                <div>
                  {$i18n.t('gliderEvent.title--hours-until-next')}:
                  {$i18n.t('gliderEvent.value--hours', {hours: event.nextInspectionHours})}
                </div>
              {/if}
            </dd>
          {/if}
        </dl>
        {#if event.notes !== undefined}
          <p class="event-notes">{event.notes}</p>
        {/if}
      </article>
    {/each}
  </div>
{/if}

<style>
  .event-list {
    display: grid;
    gap: 1rem;
  }

  .event-heading {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
  }

  .event-actions {
    display: flex;
    gap: 0.5rem;
  }

  .event-heading button {
    background: transparent;
    border: none;
    cursor: pointer;
  }

  .professional-note {
    margin-top: 0.5rem;
    margin-bottom: 0.75rem;
  }

  .event-details {
    display: grid;
    grid-template-columns: minmax(10rem, max-content) 1fr;
    column-gap: 1rem;
    row-gap: 0.4rem;
    margin-top: 1rem;
  }

  .event-notes {
    margin-top: 1rem;
    white-space: pre-wrap;
  }

  @media (max-width: 500px) {
    .event-details {
      grid-template-columns: 1fr;
    }

    .event-details dd {
      margin-bottom: 0.5rem;
    }
  }
</style>
