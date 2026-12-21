<script lang="ts">
  import {apiDelete, extractResponseError} from '#lib/api.ts';
  import DialogModal from '#lib/components/DialogModal.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {today} from '#lib/dates.ts';
  import {formatDuration, formatFileSize} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash} from '#lib/stores.ts';

  import {refreshAll} from '$app/navigation';
  import {resolve} from '$app/paths';

  import NextInspectionProgress from '../NextInspectionProgress.svelte';
  import {gliderEventDocumentUrl, type GliderEvent, type GliderEventType} from '../api';
  import {getTotalUse, gliderCertificationLabel} from '../glider-details';
  import {
    documentIcon,
    flightReferenceName,
    getGliderTimeline,
    getNextInspectionView,
    gliderTimelineEntryLabel,
  } from '../glider-events';

  import type {Data} from './+page';

  export let data: Data;

  $: glider = data.glider;
  $: inspection = getNextInspectionView(glider, $today);
  $: timeline = getGliderTimeline(glider, data.events);
  $: totalUse = getTotalUse(glider);
  $: priorUse = [
    glider.priorFlights === undefined
      ? undefined
      : $i18n.t('glider.value--flights', {count: glider.priorFlights}),
    glider.priorHours === undefined
      ? undefined
      : $i18n.t('gliderEvent.value--hours', {hours: glider.priorHours}),
  ]
    .filter((part) => part !== undefined)
    .join(' · ');
  $: flightTimeIncomplete = !glider.stats.secondsComplete || inspection?.hours?.complete === false;

  // Timeline dot colour (by kind of event) and icon per event type
  const DOTS: Record<
    GliderEventType | 'acquisition' | 'end_of_ownership',
    {colour: string; icon: string}
  > = {
    acquisition: {colour: 'is-ownership', icon: 'fa-cart-shopping'},
    end_of_ownership: {colour: 'is-ownership', icon: 'fa-box-archive'},
    official_inspection: {colour: 'is-official', icon: 'fa-stamp'},
    professional_inspection: {colour: 'is-professional', icon: 'fa-clipboard-check'},
    self_inspection: {colour: 'is-self', icon: 'fa-magnifying-glass'},
    repair: {colour: 'is-repair', icon: 'fa-screwdriver-wrench'},
    tree_landing: {colour: 'is-incident', icon: 'fa-tree'},
    other_incident: {colour: 'is-incident', icon: 'fa-triangle-exclamation'},
    other: {colour: 'is-other', icon: 'fa-tag'},
  };

  let flashes: Flashes;
  let eventToDelete: GliderEvent | undefined;
  let deleting = false;
  let deleteError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  async function deleteEvent(): Promise<void> {
    if (eventToDelete === undefined) {
      return;
    }
    deleting = true;
    try {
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
    } catch (error) {
      // E.g. no network connection. The event stays in the history, so it can be deleted again.
      deleteError = {
        type: 'api-error',
        message: error instanceof Error ? error.message : String(error),
      };
    } finally {
      deleting = false;
      eventToDelete = undefined;
    }
    flashes.update(true);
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
    message={[
      $i18n.t('gliderEvent.prose--delete-confirm', {date: eventToDelete.eventDate}),
      ...(eventToDelete.documents.length > 0
        ? [$i18n.t('gliderEvent.prose--delete-documents-warning')]
        : []),
    ].join(' ')}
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
        {data.glider.name}
      </a>
    </li>
  </ul>
</nav>

<Flashes bind:this={flashes} />

<h2 class="title is-2">{glider.name}</h2>

<div class="is-flex is-justify-content-space-between mb-5">
  <div class="left">
    <a href={resolve(`gliders/${glider.id}/edit/`)} class="button is-light">
      {$i18n.t('glider.action--edit-this-glider')}
    </a>
  </div>
</div>

{#snippet header(icon: string, label: string)}
  <th>
    <span class="icon is-small"><i class="fa-solid {icon}"></i></span>&nbsp;&nbsp;{label}
  </th>
{/snippet}

<section class="glider-details">
  <table class="table is-fullwidth is-striped is-hoverable">
    <tbody>
      <tr>
        {@render header('fa-ruler', $i18n.t('glider.title--size'))}
        <td>{glider.size ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-palette', $i18n.t('glider.title--color'))}
        <td>{glider.color ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-certificate', $i18n.t('glider.title--certification'))}
        <td>
          {glider.certification === undefined
            ? '-'
            : gliderCertificationLabel(glider.certification, $i18n)}
        </td>
      </tr>
      <tr>
        {@render header('fa-weight-hanging', $i18n.t('glider.title--weight-range'))}
        <td>{glider.weightRange ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-barcode', $i18n.t('glider.title--serial-number'))}
        <td>{glider.serialNumber ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-industry', $i18n.t('glider.title--year-of-manufacture'))}
        <td>{glider.yearOfManufacture ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-calendar-alt', $i18n.t('glider.title--since'))}
        <td>{glider.since ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-calendar-alt', $i18n.t('glider.title--until'))}
        <td>{glider.until ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-shopping-cart', $i18n.t('glider.title--source'))}
        <td>{glider.source ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-euro-sign', $i18n.t('glider.title--cost'))}
        <td>{glider.cost ?? '-'}</td>
      </tr>
      <tr>
        {@render header('fa-plane-departure', $i18n.t('gliders.column--flights'))}
        <td>{glider.stats.flights}</td>
      </tr>
      <tr>
        {@render header('fa-clock', $i18n.t('glider.title--flight-hours'))}
        <td>
          {formatDuration(glider.stats.seconds)}{#if !glider.stats.secondsComplete}&nbsp;<sup>
              1
            </sup>{/if}
        </td>
      </tr>
      <tr>
        {@render header('fa-clock-rotate-left', $i18n.t('glider.title--prior-use'))}
        <td>{priorUse || '-'}</td>
      </tr>
      {#if totalUse !== undefined}
        <tr>
          {@render header('fa-calculator', $i18n.t('glider.title--total-use'))}
          <td>
            {$i18n.t('glider.value--flights', {count: totalUse.flights})} · {$i18n.t(
              'glider.value--flight-time',
              {duration: formatDuration(totalUse.seconds)},
            )}{#if !glider.stats.secondsComplete}&nbsp;<sup>1</sup>{/if}
          </td>
        </tr>
      {/if}
      <tr>
        {@render header('fa-stamp', $i18n.t('gliders.column--next-inspection'))}
        {#if inspection === undefined}
          <td>-</td>
        {:else}
          <td class="next-inspection" data-status={inspection.status}>
            <NextInspectionProgress {inspection} today={$today} />
          </td>
        {/if}
      </tr>
      <tr>
        {@render header('fa-comment', $i18n.t('glider.title--comment'))}
        <td class="preserve-newlines">{glider.comment ?? '-'}</td>
      </tr>
    </tbody>
  </table>
</section>

{#if flightTimeIncomplete}
  <p class="content">
    <small><sup>1</sup> {$i18n.t('gliders.prose--warning-incomplete')}</small>
  </p>
{/if}

<h3 class="title is-3 history-title">{$i18n.t('gliderEvent.title--history')}</h3>
<p class="content">
  <a class="button is-primary" href={resolve(`gliders/${data.glider.id}/events/add/`)}>
    {$i18n.t('gliderEvent.title--add-event')}
  </a>
</p>

{#if timeline.length === 0}
  <p class="content">{$i18n.t('gliderEvent.prose--empty')}</p>
{:else}
  <ol class="timeline">
    {#each timeline as entry (entry.kind === 'event' ? entry.event.id : entry.kind)}
      {@const dot = DOTS[entry.kind === 'event' ? entry.event.eventType : entry.kind]}
      <li
        class="timeline-item"
        data-timeline-entry={entry.kind}
        data-event-id={entry.kind === 'event' ? entry.event.id : undefined}
      >
        <span class="timeline-dot {dot.colour}" aria-hidden="true">
          <i class="fa-solid {dot.icon}"></i>
        </span>
        <article class="event-box">
          <h3 class="title is-4">{gliderTimelineEntryLabel(entry, $i18n)}</h3>
          <p class="subtitle is-6">{entry.date}</p>

          {#if entry.kind === 'acquisition' && (glider.source !== undefined || glider.cost !== undefined)}
            <dl class="details">
              {#if glider.source !== undefined}
                <dt>{$i18n.t('glider.title--source')}</dt>
                <dd>{glider.source}</dd>
              {/if}
              {#if glider.cost !== undefined}
                <dt>{$i18n.t('glider.title--cost')}</dt>
                <dd>{glider.cost}</dd>
              {/if}
            </dl>
          {/if}

          {#if entry.kind === 'event'}
            {@const event = entry.event}

            {#if event.eventType === 'professional_inspection'}
              <p class="professional-note">
                <span class="icon is-small" aria-hidden="true">
                  <i class="fa-solid fa-circle-info"></i>
                </span>
                <em>{$i18n.t('gliderEvent.hint--professional-inspection')}</em>
              </p>
              {#if event.countsForNextInspection}
                <span class="tag is-info">
                  {$i18n.t('gliderEvent.prose--counts-for-next-inspection')}
                </span>
              {/if}
            {/if}

            {#if event.performedBy !== undefined || event.cost !== undefined || event.flight !== undefined || event.nextInspectionMonths !== undefined || event.nextInspectionHours !== undefined || event.notes !== undefined || event.documents.length > 0}
              <dl class="details">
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
                {#if event.nextInspectionMonths !== undefined}
                  <dt>{$i18n.t('gliderEvent.title--months-until-next')}</dt>
                  <dd>
                    {$i18n.t('gliderEvent.value--months', {count: event.nextInspectionMonths})}
                  </dd>
                {/if}
                {#if event.nextInspectionHours !== undefined}
                  <dt>{$i18n.t('gliderEvent.title--hours-until-next')}</dt>
                  <dd>{$i18n.t('gliderEvent.value--hours', {hours: event.nextInspectionHours})}</dd>
                {/if}
                {#if event.notes !== undefined}
                  <dt>{$i18n.t('gliderEvent.title--notes')}</dt>
                  <dd class="multiline">{event.notes}</dd>
                {/if}
                {#if event.documents.length > 0}
                  <dt>{$i18n.t('gliderEvent.title--documents')}</dt>
                  <dd>
                    <ul class="documents">
                      {#each event.documents as document (document.id)}
                        <li>
                          <span class="icon">
                            <i class="fa-solid {documentIcon(document.contentType)}"></i>
                          </span>
                          <a
                            href={gliderEventDocumentUrl(glider.id, event.id, document.id)}
                            rel="external"
                          >
                            {document.filename}
                          </a>
                          <span class="size">({formatFileSize(document.sizeBytes)})</span>
                        </li>
                      {/each}
                    </ul>
                  </dd>
                {/if}
              </dl>
            {/if}

            <div class="buttons are-small event-actions">
              <a
                class="button is-light"
                href={resolve(`gliders/${data.glider.id}/events/${event.id}/edit/`)}
              >
                {$i18n.t('gliderEvent.action--edit-event')}
              </a>
              <button class="button is-light is-danger" on:click={() => (eventToDelete = event)}>
                {$i18n.t('gliderEvent.action--delete-event')}
              </button>
            </div>
          {/if}
        </article>
      </li>
    {/each}
  </ol>
{/if}

<style>
  /* Vertical timeline: a dot per event, connected by a line */
  .timeline {
    --timeline-dot-size: 2rem;
    /* Aligned with the event title inside the box */
    --timeline-dot-top: 0.9rem;
    --timeline-line-x: 1rem;
    --timeline-indent: 2.75rem;
    list-style: none;
    margin: 0;
    padding-left: var(--timeline-indent);
  }

  .timeline-item {
    position: relative;
    padding-bottom: 1rem;
  }

  .timeline-item:not(:last-child)::before {
    content: '';
    position: absolute;
    left: calc(var(--timeline-line-x) - var(--timeline-indent) - 1px);
    top: calc(var(--timeline-dot-top) + var(--timeline-dot-size) / 2);
    bottom: calc(-1 * (var(--timeline-dot-top) + var(--timeline-dot-size) / 2));
    width: 2px;
    background: var(--bulma-border);
  }

  .timeline-dot {
    position: absolute;
    left: calc(var(--timeline-line-x) - var(--timeline-indent) - var(--timeline-dot-size) / 2);
    top: var(--timeline-dot-top);
    width: var(--timeline-dot-size);
    height: var(--timeline-dot-size);
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 0.85rem;
    color: #fff;
    background: var(--bulma-grey);
    /* Separate the dot from the line with a ring in the background colour */
    box-shadow: 0 0 0 3px var(--bulma-scheme-main);
    z-index: 1;
  }

  .timeline-dot.is-official {
    color: var(--bulma-link-invert);
    background: var(--bulma-link);
  }

  .timeline-dot.is-professional {
    color: var(--bulma-info-invert);
    background: var(--bulma-info);
  }

  .timeline-dot.is-self {
    background: var(--bulma-grey);
  }

  .timeline-dot.is-repair {
    color: var(--bulma-warning-invert);
    background: var(--bulma-warning);
  }

  /* Purple, which Bulma lacks, to set it apart from the blue inspection dots */
  .timeline-dot.is-other {
    color: #fff;
    background: hsl(271, 55%, 58%);
  }

  .timeline-dot.is-ownership {
    color: var(--bulma-success-invert);
    background: var(--bulma-success);
  }

  .timeline-dot.is-incident {
    color: var(--bulma-danger-invert);
    background: var(--bulma-danger);
  }

  .event-box {
    border: 1px solid var(--bulma-border-weak);
    border-radius: var(--bulma-radius);
    padding: 1rem 1.25rem;
  }

  .event-box > .subtitle {
    margin-bottom: 0;
  }

  .event-actions {
    margin-top: 1rem;
  }

  /* Explanation of the event type, set apart from the user's own data */
  .professional-note {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    margin-top: 0.5rem;
    margin-bottom: 0.75rem;
    font-size: 0.85em;
    color: var(--bulma-text-weak);
  }

  .details {
    display: grid;
    /* Fixed label width, so that the values of all events line up. Longer labels wrap. */
    grid-template-columns: 15rem 1fr;
    align-items: baseline;
    column-gap: 1rem;
    row-gap: 0.4rem;
    margin-top: 1rem;
  }

  /* Labels are set apart from the values */
  .details dt {
    font-size: 0.85em;
    font-weight: 600;
    color: var(--bulma-text-weak);
  }

  .multiline {
    white-space: pre-wrap;
  }

  .documents {
    list-style: none;
  }

  .documents .size {
    color: var(--bulma-text-weak);
  }

  .glider-details th {
    white-space: nowrap;
  }

  .history-title {
    margin-top: 2.5rem;
  }

  @media (max-width: 500px) {
    .details {
      grid-template-columns: 1fr;
    }

    .details {
      row-gap: 0;
    }

    .details dd {
      margin-bottom: 0.75rem;
    }
  }
</style>
