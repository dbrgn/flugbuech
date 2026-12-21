<script lang="ts">
  import {onMount} from 'svelte';

  import {getLoginUrl} from '#lib/auth.ts';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash} from '#lib/stores.ts';
  import {reactive} from '#lib/svelte.ts';
  import {guardUnsavedChanges} from '#lib/unsaved-changes.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import {SubmitError} from '../flights/api';

  import {
    addApiGliderEvent,
    editApiGliderEvent,
    GLIDER_EVENT_TYPES,
    type FlightReference,
    type Glider,
    type GliderEvent,
    type GliderEventFormData,
    type GliderEventType,
  } from './api';
  import {
    canHavePerformerAndCost,
    canLinkFlight,
    canSetNextInspection,
    flightReferenceName,
    gliderEventTypeLabel,
    MAX_NEXT_INSPECTION_MONTHS,
  } from './glider-events';

  export let glider: Glider;
  /** Flights of this glider, which can be linked */
  export let flights: FlightReference[];
  export let event: GliderEvent | undefined = undefined;

  // Keep offering an already linked flight, even if it was moved to another glider since
  const linkedFlight = event?.flight;
  const flightOptions =
    linkedFlight === undefined || flights.some((flight) => flight.id === linkedFlight.id)
      ? flights
      : [linkedFlight, ...flights];

  let eventType: GliderEventType = event?.eventType ?? 'official_inspection';
  let eventDate = event?.eventDate ?? '';
  let performedBy = event?.performedBy ?? '';
  let cost: number | null = event?.cost ?? null;
  let notes = event?.notes ?? '';
  let flightId: number | undefined = event?.flight?.id;
  let countsForNextInspection = event?.countsForNextInspection ?? false;
  let nextInspectionMonths: number | null = event?.nextInspectionMonths ?? null;
  let nextInspectionHours: number | null = event?.nextInspectionHours ?? null;

  const unsavedChanges = guardUnsavedChanges(() => [
    eventType,
    eventDate,
    performedBy,
    cost,
    notes,
    flightId,
    countsForNextInspection,
    nextInspectionMonths,
    nextInspectionHours,
  ]);

  // Fields that don't apply to the selected event type are hidden, but keep their values while
  // editing, so that nothing is lost when switching back. They are neither validated nor saved.
  $: marked = eventType === 'professional_inspection' && countsForNextInspection;
  $: withThresholds = canSetNextInspection(eventType, countsForNextInspection);
  $: withPerformerAndCost = canHavePerformerAndCost(eventType);
  $: withFlight = canLinkFlight(eventType);

  const fields = [
    'eventType',
    'eventDate',
    'cost',
    'nextInspectionMonths',
    'nextInspectionHours',
  ] as const;
  let fieldErrors: Record<(typeof fields)[number], string | undefined> = {
    eventType: undefined,
    eventDate: undefined,
    cost: undefined,
    nextInspectionMonths: undefined,
    nextInspectionHours: undefined,
  };

  function validateEventDate(): void {
    fieldErrors = {
      ...fieldErrors,
      eventDate: eventDate === '' ? $i18n.t('gliderEvent.warning--date-empty') : undefined,
    };
  }
  $: reactive(validateEventDate, [eventDate]);

  function validateCost(): void {
    fieldErrors = {
      ...fieldErrors,
      cost:
        cost !== null && (!Number.isInteger(cost) || cost < 0)
          ? $i18n.t('gliderEvent.warning--cost-invalid')
          : undefined,
    };
  }
  $: reactive(validateCost, [cost]);

  function isPositiveInteger(value: number, max = Infinity): boolean {
    return Number.isInteger(value) && value > 0 && value <= max;
  }

  function validateNextInspectionMonths(): void {
    fieldErrors = {
      ...fieldErrors,
      nextInspectionMonths:
        nextInspectionMonths !== null &&
        !isPositiveInteger(nextInspectionMonths, MAX_NEXT_INSPECTION_MONTHS)
          ? $i18n.t('gliderEvent.warning--months-invalid', {max: MAX_NEXT_INSPECTION_MONTHS})
          : undefined,
    };
  }
  $: reactive(validateNextInspectionMonths, [nextInspectionMonths]);

  function validateNextInspectionHours(): void {
    fieldErrors = {
      ...fieldErrors,
      nextInspectionHours:
        nextInspectionHours !== null && !isPositiveInteger(nextInspectionHours)
          ? $i18n.t('gliderEvent.warning--hours-invalid')
          : undefined,
    };
  }
  $: reactive(validateNextInspectionHours, [nextInspectionHours]);

  function resetErrors(): void {
    for (const field of fields) {
      fieldErrors[field] = undefined;
    }
  }
  onMount(resetErrors);

  let submitEnabled = true;
  let submitting = false;
  let submitError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  async function submitForm(): Promise<void> {
    submitEnabled = false;
    validateEventDate();
    validateCost();
    validateNextInspectionMonths();
    validateNextInspectionHours();
    const visibleFieldErrors = [
      fieldErrors.eventType,
      fieldErrors.eventDate,
      withPerformerAndCost ? fieldErrors.cost : undefined,
      withThresholds ? fieldErrors.nextInspectionMonths : undefined,
      withThresholds ? fieldErrors.nextInspectionHours : undefined,
    ];
    const allFieldsValid = visibleFieldErrors.every((error) => error === undefined);
    if (!allFieldsValid) {
      setTimeout(() => (submitEnabled = true), 200);
      return;
    }

    const formData: GliderEventFormData = {
      eventType,
      eventDate,
      countsForNextInspection: marked,
      ...(withPerformerAndCost && performedBy.trim() !== ''
        ? {performedBy: performedBy.trim()}
        : {}),
      ...(withPerformerAndCost && cost !== null ? {cost} : {}),
      ...(notes.trim() !== '' ? {notes: notes.trim()} : {}),
      ...(withFlight && flightId !== undefined ? {flightId} : {}),
      ...(withThresholds && nextInspectionMonths !== null ? {nextInspectionMonths} : {}),
      ...(withThresholds && nextInspectionHours !== null ? {nextInspectionHours} : {}),
    };

    submitting = true;
    try {
      if (event === undefined) {
        await addApiGliderEvent(glider.id, formData);
      } else {
        await editApiGliderEvent(glider.id, event.id, formData);
      }
      addFlash({
        message:
          event === undefined
            ? $i18n.t('gliderEvent.prose--add-success')
            : $i18n.t('gliderEvent.prose--update-success'),
        severity: 'success',
        icon: 'fa-circle-check',
      });
      unsavedChanges.markSaved();
      await goto(resolve(`gliders/${glider.id}/`));
    } catch (error: unknown) {
      if (error instanceof SubmitError) {
        submitError = error.data;
      } else {
        throw error;
      }
    } finally {
      submitting = false;
      submitEnabled = true;
    }
  }
</script>

{#if submitError?.type === 'authentication'}
  <MessageModal
    type="warning"
    title={$i18n.t('common.error--authentication-error')}
    message={$i18n.t('common.error--login-session-expired')}
    showClose={false}
  >
    <section slot="buttons">
      <a
        href={getLoginUrl(
          event === undefined
            ? `/gliders/${glider.id}/events/add/`
            : `/gliders/${glider.id}/events/${event.id}/edit/`,
        )}
        class="button is-warning"
      >
        {$i18n.t('navigation.login')}
      </a>
    </section>
  </MessageModal>
{:else if submitError?.type === 'api-error'}
  <MessageModal
    type="error"
    title={$i18n.t('common.error--api-error')}
    message={$i18n.t(
      event === undefined ? 'gliderEvent.error--add-error' : 'gliderEvent.error--update-error',
      {
        message: submitError.message,
      },
    )}
    showClose={true}
    on:closed={() => (submitError = undefined)}
  />
{/if}

<slot name="title" />

<div class="spaced-headers">
  <form
    method="post"
    novalidate
    inert={submitting}
    on:submit={(submitEvent) => {
      submitEvent.preventDefault();
      void submitForm();
    }}
  >
    <label class="label" for="eventType">{$i18n.t('gliderEvent.title--type')} *</label>
    <div class="field">
      <div class="control">
        <div class="select">
          <select id="eventType" bind:value={eventType}>
            {#each GLIDER_EVENT_TYPES as type (type)}
              <option value={type}>{gliderEventTypeLabel(type, $i18n)}</option>
            {/each}
          </select>
        </div>
      </div>
    </div>

    <label class="label" for="eventDate">{$i18n.t('gliderEvent.title--date')} *</label>
    <div class="field">
      <input
        class="input"
        class:error={fieldErrors.eventDate !== undefined}
        type="date"
        id="eventDate"
        bind:value={eventDate}
      />
      {#if fieldErrors.eventDate !== undefined}
        <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.eventDate})}</div>
      {/if}
    </div>

    {#if withPerformerAndCost}
      <div class="columns">
        <div class="column">
          <label class="label" for="performedBy">
            {$i18n.t('gliderEvent.title--performed-by')}
          </label>
          <input class="input" type="text" id="performedBy" bind:value={performedBy} />
        </div>
        <div class="column">
          <label class="label" for="cost">{$i18n.t('gliderEvent.title--cost')}</label>
          <input
            class="input"
            class:error={fieldErrors.cost !== undefined}
            type="number"
            min="0"
            step="1"
            id="cost"
            bind:value={cost}
          />
          {#if fieldErrors.cost !== undefined}
            <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.cost})}</div>
          {/if}
        </div>
      </div>
    {/if}

    <label class="label" for="notes">{$i18n.t('gliderEvent.title--notes')}</label>
    <div class="field">
      <textarea class="textarea" id="notes" bind:value={notes}></textarea>
    </div>

    {#if withFlight}
      <label class="label" for="flightId">{$i18n.t('gliderEvent.title--flight')}</label>
      <div class="field">
        <div class="control">
          <div class="select">
            <select id="flightId" bind:value={flightId}>
              <option value={undefined}>{$i18n.t('gliderEvent.title--no-flight')}</option>
              {#each flightOptions as flight (flight.id)}
                <option value={flight.id}>{flightReferenceName(flight, $i18n)}</option>
              {/each}
            </select>
          </div>
        </div>
      </div>
    {/if}

    {#if eventType === 'professional_inspection'}
      <div class="field">
        <p class="formhint">{$i18n.t('gliderEvent.hint--professional-inspection')}</p>
        <label class="checkbox" for="countsForNextInspection">
          <input
            type="checkbox"
            id="countsForNextInspection"
            bind:checked={countsForNextInspection}
          />
          {$i18n.t('gliderEvent.prose--counts-for-next-inspection')}
        </label>
        <p class="formhint">{$i18n.t('gliderEvent.hint--counts-for-next-inspection')}</p>
      </div>
    {/if}

    {#if withThresholds}
      <div class="columns">
        <div class="column">
          <label class="label" for="nextInspectionMonths">
            {$i18n.t('gliderEvent.title--months-until-next')}
          </label>
          <input
            class="input"
            class:error={fieldErrors.nextInspectionMonths !== undefined}
            type="number"
            min="1"
            max={MAX_NEXT_INSPECTION_MONTHS}
            step="1"
            id="nextInspectionMonths"
            bind:value={nextInspectionMonths}
          />
          <p class="formhint">{$i18n.t('gliderEvent.hint--next-months')}</p>
          {#if fieldErrors.nextInspectionMonths !== undefined}
            <div class="field-error">
              {$i18n.t('common.error', {message: fieldErrors.nextInspectionMonths})}
            </div>
          {/if}
        </div>
        <div class="column">
          <label class="label" for="nextInspectionHours">
            {$i18n.t('gliderEvent.title--hours-until-next')}
          </label>
          <input
            class="input"
            class:error={fieldErrors.nextInspectionHours !== undefined}
            type="number"
            min="1"
            step="1"
            id="nextInspectionHours"
            bind:value={nextInspectionHours}
          />
          <p class="formhint">{$i18n.t('gliderEvent.hint--next-hours')}</p>
          {#if fieldErrors.nextInspectionHours !== undefined}
            <div class="field-error">
              {$i18n.t('common.error', {message: fieldErrors.nextInspectionHours})}
            </div>
          {/if}
        </div>
      </div>
    {/if}

    <div class="content control submitcontrols">
      <button
        class="button is-primary"
        class:is-loading={submitting}
        disabled={!submitEnabled}
        type="submit"
      >
        {$i18n.t('common.action--submit')}
      </button>
    </div>
    <p class="content"><small><em>* {$i18n.t('common.hint--required-fields')}</em></small></p>
  </form>
</div>

<style>
  .field input.error {
    border: 1px solid #ff3860;
  }

  .field-error {
    color: #ff3860;
    font-size: 0.8em;
    margin-top: 0.25em;
    margin-bottom: 0.75em;
  }

  .field .formhint {
    margin-top: 0.4em;
    margin-bottom: 0.4em;
  }
</style>
