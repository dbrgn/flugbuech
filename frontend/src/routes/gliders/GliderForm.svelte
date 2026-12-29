<script lang="ts">
  import {onMount} from 'svelte';

  import {apiPost, extractResponseError} from '#lib/api.ts';
  import {unreachable} from '#lib/assert.ts';
  import {getLoginUrl} from '#lib/auth.ts';
  import CurrencySelect from '#lib/components/CurrencySelect.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {initialCostCurrency, isCostCurrencyMissing} from '#lib/currency.ts';
  import {i18n} from '#lib/i18n.ts';
  import type {f64} from '#lib/number-types.ts';
  import {addFlash} from '#lib/stores.ts';
  import {reactive} from '#lib/svelte.ts';
  import {guardUnsavedChanges} from '#lib/unsaved-changes.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import {GLIDER_CERTIFICATIONS, type Glider, type GliderCertification} from './api';
  import {gliderCertificationLabel, YEAR_OF_MANUFACTURE_RANGE} from './glider-details';

  // Props
  export let glider: Glider | undefined = undefined;
  /** Currency to preselect if there is no cost yet */
  export let defaultCurrency: string | undefined = undefined;

  // Form values
  let manufacturer: string = glider?.manufacturer ?? '';
  let model: string = glider?.model ?? '';
  let since: string = glider?.since ?? '';
  let until: string = glider?.until ?? '';
  let source: string = glider?.source ?? '';
  let cost: f64 | null = glider?.cost ?? null;
  let costCurrency = initialCostCurrency(glider, defaultCurrency);
  let comment: string = glider?.comment ?? '';
  let serialNumber: string = glider?.serialNumber ?? '';
  let size: string = glider?.size ?? '';
  let color: string = glider?.color ?? '';
  let certification: GliderCertification | null = glider?.certification ?? null;
  let weightRange: string = glider?.weightRange ?? '';
  let yearOfManufacture: f64 | null = glider?.yearOfManufacture ?? null;
  let priorFlights: f64 | null = glider?.priorFlights ?? null;
  let priorHours: f64 | null = glider?.priorHours ?? null;

  // Warn before leaving with unsaved changes
  const unsavedChanges = guardUnsavedChanges(() => [
    manufacturer,
    model,
    since,
    until,
    source,
    cost,
    costCurrency,
    comment,
    serialNumber,
    size,
    color,
    certification,
    weightRange,
    yearOfManufacture,
    priorFlights,
    priorHours,
  ]);

  // Validation
  const fields = [
    'manufacturer',
    'model',
    'since',
    'until',
    'source',
    'cost',
    'costCurrency',
    'comment',
    'yearOfManufacture',
    'priorFlights',
    'priorHours',
  ] as const;
  let fieldErrors: Record<(typeof fields)[number], string | undefined> = {
    manufacturer: undefined,
    model: undefined,
    since: undefined,
    until: undefined,
    source: undefined,
    cost: undefined,
    costCurrency: undefined,
    comment: undefined,
    yearOfManufacture: undefined,
    priorFlights: undefined,
    priorHours: undefined,
  };
  function validateManufacturer(): void {
    fieldErrors = {
      ...fieldErrors,
      manufacturer:
        manufacturer.length < 1 ? $i18n.t('glider.warning--manufacturer-empty') : undefined,
    };
  }
  $: reactive(validateManufacturer, [manufacturer]);
  function validateModel(): void {
    fieldErrors = {
      ...fieldErrors,
      model: model.length < 1 ? $i18n.t('glider.warning--model-empty') : undefined,
    };
  }
  $: reactive(validateModel, [model]);
  function validateUntil(): void {
    fieldErrors = {
      ...fieldErrors,
      until:
        since !== null && until !== null && new Date(since) > new Date(until)
          ? $i18n.t('glider.warning--until-earlier-than-since')
          : undefined,
    };
  }
  $: reactive(validateUntil, [since, until]);
  function validateCost(): void {
    fieldErrors = {
      ...fieldErrors,
      cost: cost !== null && cost < 0 ? $i18n.t('glider.warning--cost-negative') : undefined,
    };
  }
  $: reactive(validateCost, [cost]);
  function validateCostCurrency(): void {
    fieldErrors = {
      ...fieldErrors,
      costCurrency: isCostCurrencyMissing(cost, costCurrency, glider)
        ? $i18n.t('currency.warning--missing')
        : undefined,
    };
  }
  // A missing currency is only reported when submitting, not already while entering the cost
  function clearCostCurrencyError(): void {
    fieldErrors = {...fieldErrors, costCurrency: undefined};
  }
  $: reactive(clearCostCurrencyError, [cost, costCurrency]);
  function isNonNegativeInteger(value: f64 | null): boolean {
    return value === null || (Number.isInteger(value) && value >= 0);
  }
  function validateYearOfManufacture(): void {
    const {min, max} = YEAR_OF_MANUFACTURE_RANGE;
    fieldErrors = {
      ...fieldErrors,
      yearOfManufacture:
        yearOfManufacture !== null &&
        !(
          Number.isInteger(yearOfManufacture) &&
          yearOfManufacture >= min &&
          yearOfManufacture <= max
        )
          ? $i18n.t('glider.warning--year-of-manufacture-invalid', {min, max})
          : undefined,
    };
  }
  $: reactive(validateYearOfManufacture, [yearOfManufacture]);
  function validatePriorUse(): void {
    fieldErrors = {
      ...fieldErrors,
      priorFlights: isNonNegativeInteger(priorFlights)
        ? undefined
        : $i18n.t('glider.warning--prior-flights-invalid'),
      priorHours: isNonNegativeInteger(priorHours)
        ? undefined
        : $i18n.t('glider.warning--prior-hours-invalid'),
    };
  }
  $: reactive(validatePriorUse, [priorFlights, priorHours]);
  function validateAll(): void {
    validateManufacturer();
    validateModel();
    validateCost();
    validateCostCurrency();
    validateYearOfManufacture();
    validatePriorUse();
  }
  function resetErrors(): void {
    for (const field of fields) {
      fieldErrors[field] = undefined;
    }
  }

  // Error handling
  let submitEnabled = true;
  let submitting = false; // While submitting, the form is not editable, so that no edits are lost by the redirect
  let submitError: {type: 'authentication'} | {type: 'api-error'; message: string} | undefined;

  async function submitForm(): Promise<void> {
    submitEnabled = false;
    validateAll();
    const allFieldsValid = Object.values(fieldErrors).every((error) => error === undefined);
    if (allFieldsValid) {
      // Submit glider to API
      console.log(glider === undefined ? 'Sending new glider to API' : 'Updating glider via API');
      const url = glider === undefined ? '/api/v1/gliders/' : `/api/v1/gliders/${glider.id}`;
      submitting = true;
      try {
        const response = await apiPost(url, {
          manufacturer,
          model,
          since,
          until,
          source,
          cost,
          costCurrency: cost === null ? null : (costCurrency ?? null),
          comment,
          serialNumber,
          size,
          color,
          certification,
          weightRange,
          yearOfManufacture,
          priorFlights,
          priorHours,
        });
        switch (response.status) {
          case 201:
          case 204: {
            // Success
            const name = size.trim()
              ? `${manufacturer} ${model} (${size.trim()})`
              : `${manufacturer} ${model}`;
            addFlash({
              message:
                glider === undefined
                  ? $i18n.t('glider.prose--add-success', {name})
                  : $i18n.t('glider.prose--update-success', {name}),
              severity: 'success',
              icon: 'fa-circle-check',
            });
            unsavedChanges.markSaved();
            await goto(resolve('gliders/'));
            break;
          }
          case 401:
            submitError = {type: 'authentication'};
            break;
          default: {
            submitError = {
              type: 'api-error',
              message: await extractResponseError(response),
            };
            break;
          }
        }
      } finally {
        submitting = false;
        submitEnabled = true;
      }
    } else {
      console.warn('Some fields are not valid, not submitting form');
      setTimeout(() => (submitEnabled = true), 200);
    }
  }

  onMount(() => {
    // Reset field errors, so user is not greeted with errors on page load
    resetErrors();
  });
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
        href={getLoginUrl(glider === undefined ? '/gliders/' : `/gliders/${glider.id}/edit/`)}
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
    message={glider === undefined
      ? $i18n.t('glider.error--add-error', {message: submitError.message})
      : $i18n.t('glider.error--update-error', {message: submitError.message})}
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
    inert={submitting}
    on:submit={(event) => {
      event.preventDefault();
      void submitForm();
    }}
  >
    <label class="label" for="manufacturer">
      {$i18n.t('glider.title--manufacturer')} *
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.manufacturer !== undefined}
          type="text"
          id="manufacturer"
          name="manufacturer"
          bind:value={manufacturer}
          required
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-industry"></i>
        </div>
        <p class="formhint">
          {$i18n.t('glider.hint--manufacturer')}
        </p>
      </div>
    </div>
    {#if fieldErrors.manufacturer !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.manufacturer})}</div>
    {/if}

    <label class="label" for="model">
      {$i18n.t('glider.title--model')} *
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.model !== undefined}
          type="text"
          id="model"
          name="model"
          bind:value={model}
          required
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-parachute-box"></i>
        </div>
        <p class="formhint">
          {$i18n.t('glider.hint--model')}
        </p>
      </div>
    </div>
    {#if fieldErrors.model !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.model})}</div>
    {/if}

    <div class="columns">
      <div class="column">
        <label class="label" for="size">{$i18n.t('glider.title--size')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input class="input" type="text" id="size" name="size" bind:value={size} />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-ruler"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--size')}
            </p>
          </div>
        </div>
      </div>
      <div class="column">
        <label class="label" for="color">{$i18n.t('glider.title--color')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input class="input" type="text" id="color" name="color" bind:value={color} />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-palette"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--color')}
            </p>
          </div>
        </div>
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="certification">{$i18n.t('glider.title--certification')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <div class="select is-fullwidth">
              <select id="certification" name="certification" bind:value={certification}>
                <option value={null}>{$i18n.t('glider.certification--none')}</option>
                {#each GLIDER_CERTIFICATIONS as option (option)}
                  <option value={option}>{gliderCertificationLabel(option, $i18n)}</option>
                {/each}
              </select>
            </div>
            <div class="icon is-small is-left">
              <i class="fa-solid fa-certificate"></i>
            </div>
          </div>
        </div>
      </div>
      <div class="column">
        <label class="label" for="weightRange">{$i18n.t('glider.title--weight-range')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              type="text"
              id="weightRange"
              name="weightRange"
              bind:value={weightRange}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-weight-hanging"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--weight-range')}
            </p>
          </div>
        </div>
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="serialNumber">{$i18n.t('glider.title--serial-number')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              type="text"
              id="serialNumber"
              name="serialNumber"
              bind:value={serialNumber}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-barcode"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--serial-number')}
            </p>
          </div>
        </div>
      </div>
      <div class="column">
        <label class="label" for="yearOfManufacture">
          {$i18n.t('glider.title--year-of-manufacture')}
        </label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              class:error={fieldErrors.yearOfManufacture !== undefined}
              type="number"
              min={YEAR_OF_MANUFACTURE_RANGE.min}
              max={YEAR_OF_MANUFACTURE_RANGE.max}
              step="1"
              id="yearOfManufacture"
              name="yearOfManufacture"
              bind:value={yearOfManufacture}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-industry"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--year-of-manufacture')}
            </p>
          </div>
        </div>
        {#if fieldErrors.yearOfManufacture !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.yearOfManufacture})}
          </div>
        {/if}
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="since">{$i18n.t('glider.title--since')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              class:error={fieldErrors.since !== undefined}
              type="date"
              id="since"
              name="since"
              bind:value={since}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-calendar-alt"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--since')}
            </p>
          </div>
        </div>
        {#if fieldErrors.since !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.since})}
          </div>
        {/if}
      </div>

      <div class="column">
        <label class="label" for="until">{$i18n.t('glider.title--until')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              class:error={fieldErrors.until !== undefined}
              type="date"
              id="until"
              name="until"
              bind:value={until}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-calendar-alt"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--until')}
            </p>
          </div>
        </div>
        {#if fieldErrors.until !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.until})}
          </div>
        {/if}
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="source">{$i18n.t('glider.title--source')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input class="input" type="text" id="source" name="source" bind:value={source} />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-shopping-cart"></i>
            </div>
            <p class="formhint">
              {$i18n.t('glider.hint--source')}
            </p>
          </div>
        </div>
        {#if fieldErrors.source !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.source})}
          </div>
        {/if}
      </div>

      <div class="column">
        <label class="label" for="cost">{$i18n.t('glider.title--cost')}</label>
        <div class="field">
          <div class="cost-inputs">
            <div class="control has-icons-left">
              <input
                class="input"
                type="number"
                min="0"
                step="1"
                id="cost"
                name="cost"
                bind:value={cost}
              />
              <div class="icon is-small is-left">
                <i class="fa-solid fa-coins"></i>
              </div>
            </div>
            <CurrencySelect
              id="costCurrency"
              ariaLabel={$i18n.t('currency.title--currency')}
              invalid={fieldErrors.costCurrency !== undefined}
              bind:value={costCurrency}
            />
          </div>
          <p class="formhint">
            {$i18n.t('glider.hint--cost')}
          </p>
        </div>
        {#if fieldErrors.cost !== undefined || fieldErrors.costCurrency !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.cost ?? fieldErrors.costCurrency})}
          </div>
        {/if}
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="priorFlights">{$i18n.t('glider.title--prior-flights')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              class:error={fieldErrors.priorFlights !== undefined}
              type="number"
              min="0"
              step="1"
              id="priorFlights"
              name="priorFlights"
              bind:value={priorFlights}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-plane-departure"></i>
            </div>
          </div>
        </div>
        {#if fieldErrors.priorFlights !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.priorFlights})}
          </div>
        {/if}
      </div>
      <div class="column">
        <label class="label" for="priorHours">{$i18n.t('glider.title--prior-hours')}</label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              class="input"
              class:error={fieldErrors.priorHours !== undefined}
              type="number"
              min="0"
              step="1"
              id="priorHours"
              name="priorHours"
              bind:value={priorHours}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-clock"></i>
            </div>
          </div>
        </div>
        {#if fieldErrors.priorHours !== undefined}
          <div class="field-error in-column">
            {$i18n.t('common.error', {message: fieldErrors.priorHours})}
          </div>
        {/if}
      </div>
    </div>
    <p class="formhint prior-hint">{$i18n.t('glider.hint--prior-use')}</p>

    <label class="label" for="comment">{$i18n.t('glider.title--comment')}</label>
    <div class="field">
      <div class="control">
        <textarea class="textarea" id="comment" name="comment" bind:value={comment}></textarea>
      </div>
    </div>
    {#if fieldErrors.comment !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.comment})}</div>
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
    margin-top: -12px;
  }

  .field-error:not(.in-column) {
    margin-bottom: 12px;
  }

  .prior-hint {
    margin-top: -12px;
    margin-bottom: 12px;
  }
</style>
