<script lang="ts">
  import {onMount} from 'svelte';

  import {unreachable} from '#lib/assert.ts';
  import {getLoginUrl} from '#lib/auth.ts';
  import CurrencySelect from '#lib/components/CurrencySelect.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {
    initialCostCurrency,
    isCostCurrencyMissing,
    type CostWithCurrency,
  } from '#lib/currency.ts';
  import {i18n} from '#lib/i18n.ts';
  import type {FlightId, GliderEventDocumentId, GliderEventId} from '#lib/ids.ts';
  import type {f64} from '#lib/number-types.ts';
  import {addFlash} from '#lib/stores.ts';
  import {reactive} from '#lib/svelte.ts';
  import {guardUnsavedChanges} from '#lib/unsaved-changes.ts';

  import {goto, replaceState} from '$app/navigation';
  import {resolve} from '$app/paths';

  import {SubmitError} from '../flights/api';

  import GliderEventDocumentsField from './GliderEventDocumentsField.svelte';
  import {
    addApiGliderEvent,
    deleteApiGliderEventDocument,
    editApiGliderEvent,
    GLIDER_EVENT_TYPES,
    uploadApiGliderEventDocument,
    type FlightReference,
    type Glider,
    type GliderEvent,
    type GliderEventDocument,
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
  /** Currency to preselect if there is no cost yet */
  export let defaultCurrency: string | undefined = undefined;

  // Keep offering an already linked flight, even if it was moved to another glider since
  const linkedFlight = event?.flight;
  const flightOptions =
    linkedFlight === undefined || flights.some((flight) => flight.id === linkedFlight.id)
      ? flights
      : [linkedFlight, ...flights];

  let eventType: GliderEventType = event?.eventType ?? 'official_inspection';
  let eventDate = event?.eventDate ?? '';
  let performedBy = event?.performedBy ?? '';
  let cost: f64 | null = event?.cost ?? null;
  let costCurrency = initialCostCurrency(event, defaultCurrency);
  let notes = event?.notes ?? '';
  let flightId: FlightId | undefined = event?.flight?.id;
  let countsForNextInspection = event?.countsForNextInspection ?? false;
  let nextInspectionMonths: f64 | null = event?.nextInspectionMonths ?? null;
  let nextInspectionHours: f64 | null = event?.nextInspectionHours ?? null;

  /** ID of the saved event. Set once a new event was created, so that a retry updates it. */
  let savedEventId: GliderEventId | undefined = event?.id;
  let documents: GliderEventDocument[] = event?.documents ?? [];
  let removedDocumentIds: GliderEventDocumentId[] = [];
  let pendingDocuments: File[] = [];
  let failedDocuments = new Map<File, string>();
  let failedDocumentNames: string[] = [];
  let uploadingDocument: File | undefined;

  function eventFieldsState(): string {
    return JSON.stringify([
      eventType,
      eventDate,
      performedBy,
      cost,
      costCurrency,
      notes,
      flightId,
      countsForNextInspection,
      nextInspectionMonths,
      nextInspectionHours,
    ]);
  }

  // The event fields may be saved while some documents are not (if they fail to upload), so
  // fields that match their saved state count as clean (`null`), while pending documents and
  // removals are always unsaved changes. Dirty fields are included as they are, so that further
  // edits are detected after the user agreed to discard the changes.
  let savedEventFields = eventFieldsState();
  /** Cost as last saved. Differs from `event` once the form was saved, but documents failed. */
  let savedCost: CostWithCurrency | undefined = event;
  const unsavedChanges = guardUnsavedChanges(() => [
    eventFieldsState() === savedEventFields ? null : eventFieldsState(),
    pendingDocuments.map((file) => file.name),
    removedDocumentIds,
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
    'costCurrency',
    'nextInspectionMonths',
    'nextInspectionHours',
  ] as const;
  let fieldErrors: Record<(typeof fields)[number], string | undefined> = {
    eventType: undefined,
    eventDate: undefined,
    cost: undefined,
    costCurrency: undefined,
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

  function validateCostCurrency(): void {
    fieldErrors = {
      ...fieldErrors,
      costCurrency: isCostCurrencyMissing(cost, costCurrency, savedCost)
        ? $i18n.t('currency.warning--missing')
        : undefined,
    };
  }
  // A missing currency is only reported when submitting, not already while entering the cost
  function clearCostCurrencyError(): void {
    fieldErrors = {...fieldErrors, costCurrency: undefined};
  }
  $: reactive(clearCostCurrencyError, [cost, costCurrency]);

  function isPositiveInteger(value: f64, max = Infinity): boolean {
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

  /**
   * Delete the removed documents, then upload the pending ones, one at a time.
   *
   * Documents that fail are kept for a retry, with their error message. Return whether all
   * documents were saved. Authentication errors are thrown.
   */
  async function saveDocuments(eventId: GliderEventId): Promise<boolean> {
    failedDocuments = new Map();
    failedDocumentNames = [];

    for (const documentId of removedDocumentIds) {
      const filename = documents.find((document) => document.id === documentId)?.filename ?? '';
      try {
        await deleteApiGliderEventDocument(glider.id, eventId, documentId);
      } catch (error: unknown) {
        if (!(error instanceof SubmitError) || error.data.type === 'authentication') {
          throw error;
        }
        // The removed document isn't shown in the field anymore, so the reason is shown here
        failedDocumentNames = [...failedDocumentNames, `${filename} (${error.data.message})`];
        continue;
      }
      documents = documents.filter((document) => document.id !== documentId);
      removedDocumentIds = removedDocumentIds.filter((id) => id !== documentId);
    }

    for (const file of pendingDocuments) {
      uploadingDocument = file;
      try {
        const uploaded = await uploadApiGliderEventDocument(glider.id, eventId, file);
        documents = [...documents, uploaded];
        pendingDocuments = pendingDocuments.filter((candidate) => candidate !== file);
      } catch (error: unknown) {
        if (!(error instanceof SubmitError) || error.data.type === 'authentication') {
          throw error;
        }
        failedDocuments = new Map(failedDocuments).set(file, error.data.message);
        failedDocumentNames = [...failedDocumentNames, file.name];
      } finally {
        uploadingDocument = undefined;
      }
    }

    return failedDocumentNames.length === 0;
  }

  async function submitForm(): Promise<void> {
    submitEnabled = false;
    validateEventDate();
    validateCost();
    validateCostCurrency();
    validateNextInspectionMonths();
    validateNextInspectionHours();
    const visibleFieldErrors = [
      fieldErrors.eventType,
      fieldErrors.eventDate,
      withPerformerAndCost ? fieldErrors.cost : undefined,
      withPerformerAndCost ? fieldErrors.costCurrency : undefined,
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
      ...(withPerformerAndCost && cost !== null ? {cost, costCurrency} : {}),
      ...(notes.trim() !== '' ? {notes: notes.trim()} : {}),
      ...(withFlight && flightId !== undefined ? {flightId} : {}),
      ...(withThresholds && nextInspectionMonths !== null ? {nextInspectionMonths} : {}),
      ...(withThresholds && nextInspectionHours !== null ? {nextInspectionHours} : {}),
    };

    submitting = true;
    try {
      if (savedEventId === undefined) {
        savedEventId = await addApiGliderEvent(glider.id, formData);
        // If a document fails, the form stays open, and a retry must not create a duplicate. Without
        // documents, the form navigates away anyway, so the history is left unchanged.
        if (pendingDocuments.length > 0 || removedDocumentIds.length > 0) {
          // Deprecated, but unlike a shallow `goto`, it doesn't run `beforeNavigate`, which would
          // trip the unsaved-changes guard in the middle of the save
          await replaceState(resolve(`gliders/${glider.id}/events/${savedEventId}/edit/`), {});
        }
      } else {
        await editApiGliderEvent(glider.id, savedEventId, formData);
      }
      savedEventFields = eventFieldsState();
      savedCost = formData;

      const allDocumentsSaved = await saveDocuments(savedEventId);
      if (!allDocumentsSaved) {
        return;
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
          savedEventId === undefined
            ? `/gliders/${glider.id}/events/add/`
            : `/gliders/${glider.id}/events/${savedEventId}/edit/`,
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
      savedEventId === undefined
        ? 'gliderEvent.error--add-error'
        : 'gliderEvent.error--update-error',
      {
        message: submitError.message,
      },
    )}
    showClose={true}
    on:closed={() => (submitError = undefined)}
  />
{:else if submitError !== undefined}
  {unreachable(submitError)}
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
          <div class="cost-inputs">
            <input
              class="input"
              class:error={fieldErrors.cost !== undefined}
              type="number"
              min="0"
              step="1"
              id="cost"
              bind:value={cost}
            />
            <CurrencySelect
              id="costCurrency"
              ariaLabel={$i18n.t('currency.title--currency')}
              invalid={fieldErrors.costCurrency !== undefined}
              bind:value={costCurrency}
            />
          </div>
          {#if fieldErrors.cost !== undefined || fieldErrors.costCurrency !== undefined}
            <div class="field-error">
              {$i18n.t('common.error', {message: fieldErrors.cost ?? fieldErrors.costCurrency})}
            </div>
          {/if}
        </div>
      </div>
    {/if}

    <label class="label" for="notes">{$i18n.t('gliderEvent.title--notes')}</label>
    <div class="field">
      <textarea class="textarea" id="notes" bind:value={notes}></textarea>
    </div>

    <label class="label" for="documents">{$i18n.t('gliderEvent.title--documents')}</label>
    {#if failedDocumentNames.length > 0}
      <div class="notification is-danger is-light">
        {$i18n.t('gliderEvent.error--documents-failed', {
          filenames: failedDocumentNames.join(', '),
        })}
      </div>
    {/if}
    <GliderEventDocumentsField
      existing={documents}
      bind:removedIds={removedDocumentIds}
      bind:pending={pendingDocuments}
      failed={failedDocuments}
    />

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
      {#if uploadingDocument !== undefined}
        <p>
          <em>
            {$i18n.t('gliderEvent.prose--uploading-document', {
              filename: uploadingDocument.name,
            })}
          </em>
        </p>
      {/if}
    </div>
    <p class="content"><small><em>* {$i18n.t('common.hint--required-fields')}</em></small></p>
  </form>
</div>

<style>
  /* Amount and currency side by side */
  .cost-inputs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.5rem;
  }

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
