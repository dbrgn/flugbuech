<script lang="ts">
  import {onDestroy, onMount} from 'svelte';

  import {apiPost, extractResponseError} from '#lib/api.ts';
  import {unreachable} from '#lib/assert.ts';
  import {getLoginUrl} from '#lib/auth.ts';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import SingleMap from '#lib/components/SingleMap.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {LocationAutofill} from '#lib/location-autofill.ts';
  import type {f64} from '#lib/number-types.ts';
  import {addFlash} from '#lib/stores.ts';
  import {reactive} from '#lib/svelte.ts';
  import {guardUnsavedChanges} from '#lib/unsaved-changes.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Location} from './api';

  // Props
  export let location: Location | undefined = undefined;

  // Form values
  let name: string = location?.name ?? '';
  // Note: Normalize the country code before the unsaved changes guard captures the initial state,
  // otherwise the reactive normalization below would count as a change.
  let countryCode: string = location?.countryCode.toLocaleUpperCase() ?? '';
  let elevation: f64 | null = location?.elevation ?? null;
  let latitude: f64 | null = location?.coordinates?.lat ?? null;
  let longitude: f64 | null = location?.coordinates?.lon ?? null;

  // Warn before leaving with unsaved changes
  const unsavedChanges = guardUnsavedChanges(() => [
    name,
    countryCode,
    elevation,
    latitude,
    longitude,
  ]);

  // Input transformations
  $: if (countryCode.length > 0) {
    countryCode = countryCode.toLocaleUpperCase();
  }

  // Fill in the country code and elevation when the user changes the position
  let lookupPending = false;
  const autofill = new LocationAutofill({
    getValues: () => ({countryCode, elevation}),
    fill: (details) => {
      elevation = details.elevation;
      // At sea, there is no country code
      if (details.countryCode !== undefined) {
        countryCode = details.countryCode;
      }
    },
    onPendingChange: (pending) => (lookupPending = pending),
  });
  let destroyed = false;
  onDestroy(() => {
    destroyed = true;
    autofill.cancel();
  });

  // Element references
  let elevationInput: HTMLInputElement | null;
  let longitudeInput: HTMLInputElement | null;
  let latitudeInput: HTMLInputElement | null;

  /**
   * Whether the number input contains text that is not a number (e.g. `1.e`). Its bound value is
   * `null` then, like for an empty input.
   */
  function hasBadInput(input: HTMLInputElement | null): boolean {
    return input?.validity.badInput === true;
  }

  // Validation
  //
  // Note: The browser's validation is disabled (`novalidate`), since it would block submitting the
  // form while a lookup is still filling in required fields. Submitting waits for the lookup and
  // then runs these validations.

  // Elevations on land range from the Dead Sea shore (-430 m) to Mount Everest (8849 m)
  const MIN_ELEVATION = -500;
  const MAX_ELEVATION = 9000;

  const fields = ['name', 'countryCode', 'elevation', 'latitude', 'longitude'] as const;
  let fieldErrors: Record<(typeof fields)[number], string | undefined> = {
    name: undefined,
    countryCode: undefined,
    elevation: undefined,
    latitude: undefined,
    longitude: undefined,
  };
  function validateName(): void {
    fieldErrors = {
      ...fieldErrors,
      name: name.length < 1 ? $i18n.t('location.error--name-empty') : undefined,
    };
  }
  $: reactive(validateName, [name]);
  function validateCountryCode(): void {
    fieldErrors = {
      ...fieldErrors,
      countryCode:
        countryCode.match(/^[A-Z]{2}$/u) === null
          ? $i18n.t('location.error--country-code-2-letters')
          : undefined,
    };
  }
  $: reactive(validateCountryCode, [countryCode]);
  function validateElevation(): void {
    let error: string | undefined;
    if (
      hasBadInput(elevationInput) ||
      (elevation !== null &&
        (!Number.isInteger(elevation) || elevation < MIN_ELEVATION || elevation > MAX_ELEVATION))
    ) {
      error = $i18n.t('location.error--elevation-invalid', {
        min: MIN_ELEVATION,
        max: MAX_ELEVATION,
      });
    } else if (elevation === null) {
      error = $i18n.t('location.error--elevation-empty');
    }
    fieldErrors = {...fieldErrors, elevation: error};
  }
  $: reactive(validateElevation, [elevation]);
  function validateLatitude(): void {
    let error: string | undefined;
    if (hasBadInput(latitudeInput) || (latitude !== null && (latitude < -90 || latitude > 90))) {
      error = $i18n.t('location.error--latitude-invalid');
    } else if (longitude !== null && latitude === null) {
      error = $i18n.t('location.error--latitude-empty');
    }
    fieldErrors = {...fieldErrors, latitude: error};
  }
  $: reactive(validateLatitude, [latitude, longitude]);
  function validateLongitude(): void {
    let error: string | undefined;
    if (
      hasBadInput(longitudeInput) ||
      (longitude !== null && (longitude < -180 || longitude > 180))
    ) {
      error = $i18n.t('location.error--longitude-invalid');
    } else if (latitude !== null && longitude === null) {
      error = $i18n.t('location.error--longitude-empty');
    }
    fieldErrors = {...fieldErrors, longitude: error};
  }
  $: reactive(validateLongitude, [latitude, longitude]);
  function validateAll(): void {
    validateName();
    validateCountryCode();
    validateElevation();
    validateLatitude();
    validateLongitude();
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
    // Make the form inert right away, so that the position can't change anymore (which would start
    // a new lookup) while waiting for the pending lookup
    submitting = true;
    // Submit the country code and elevation of the current position, e.g. when submitting right
    // after entering the coordinates
    await autofill.settled();
    if (destroyed) {
      // The user left the form while waiting (e.g. using the navigation), don't submit it anymore
      return;
    }
    validateAll();
    const allFieldsValid = Object.values(fieldErrors).every((error) => error === undefined);
    if (allFieldsValid) {
      // Submit location to API
      console.log(
        location === undefined ? 'Sending new location to API' : 'Updating location via API',
      );
      const url =
        location === undefined ? '/api/v1/locations/' : `/api/v1/locations/${location.id}`;
      try {
        const response = await apiPost(url, {
          name,
          countryCode,
          elevation,
          ...(latitude !== null && longitude !== null
            ? {coordinates: {lat: latitude, lon: longitude}}
            : {}),
        });
        switch (response.status) {
          case 201:
          case 204:
            // Success
            addFlash({
              message:
                location === undefined
                  ? $i18n.t('location.prose--add-success', {name})
                  : $i18n.t('location.prose--update-success', {name}),
              severity: 'success',
              icon: 'fa-circle-check',
            });
            unsavedChanges.markSaved();
            await goto(resolve('locations/'));
            break;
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
      submitting = false;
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
        href={getLoginUrl(
          location === undefined ? '/locations/' : `/locations/${location.id}/edit/`,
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
    message={location === undefined
      ? $i18n.t('location.error--add-error', {message: submitError.message})
      : $i18n.t('location.error--update-error', {message: submitError.message})}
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
    on:submit={(event) => {
      event.preventDefault();
      void submitForm();
    }}
  >
    <label class="label" for="name">{$i18n.t('location.title--name')} *</label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.name !== undefined}
          type="text"
          id="name"
          name="name"
          bind:value={name}
          required
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-map-marker-alt"></i>
        </div>
      </div>
    </div>
    {#if fieldErrors.name !== undefined}
      <div class="field-error">
        {$i18n.t('common.error', {message: fieldErrors.name})}
      </div>
    {/if}

    <label class="label" for="country">
      {$i18n.t('location.title--country-code')} *
    </label>
    <div class="field">
      <div class="control has-icons-left" class:is-loading={lookupPending}>
        <input
          class="input"
          class:error={fieldErrors.countryCode !== undefined}
          type="text"
          id="country"
          name="country"
          minlength="2"
          maxlength="2"
          bind:value={countryCode}
          required
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-globe-americas"></i>
        </div>
      </div>
    </div>
    {#if fieldErrors.countryCode !== undefined}
      <div class="field-error">
        {$i18n.t('common.error', {message: fieldErrors.countryCode})}
      </div>
    {/if}

    <label class="label" for="elevation">
      {$i18n.t('location.title--elevation')} ({$i18n.t('common.unit--m-asl')}) *
    </label>
    <div class="field">
      <div class="control has-icons-left" class:is-loading={lookupPending}>
        <input
          class="input"
          class:error={fieldErrors.elevation !== undefined}
          type="number"
          id="elevation"
          name="elevation"
          min={MIN_ELEVATION}
          max={MAX_ELEVATION}
          step="1"
          bind:this={elevationInput}
          bind:value={elevation}
          required
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-tachometer-alt"></i>
        </div>
      </div>
    </div>
    {#if fieldErrors.elevation !== undefined}
      <div class="field-error">
        {$i18n.t('common.error', {message: fieldErrors.elevation})}
      </div>
    {/if}

    <label class="label" for="lat">
      {$i18n.t('location.title--latitude')} (WGS 84)
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.latitude !== undefined}
          type="number"
          id="lat"
          name="lat"
          min="-90"
          max="90"
          step="0.000001"
          bind:this={latitudeInput}
          bind:value={latitude}
          on:change={() => autofill.lookUp({lng: longitude, lat: latitude})}
          placeholder="47.29553"
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-map-marker-alt"></i>
        </div>
      </div>
    </div>
    {#if fieldErrors.latitude !== undefined}
      <div class="field-error">
        {$i18n.t('common.error', {message: fieldErrors.latitude})}
      </div>
    {/if}

    <label class="label" for="lng">
      {$i18n.t('location.title--longitude')} (WGS 84)
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.longitude !== undefined}
          type="number"
          id="lng"
          name="lng"
          min="-180"
          max="180"
          step="0.000001"
          bind:this={longitudeInput}
          bind:value={longitude}
          on:change={() => autofill.lookUp({lng: longitude, lat: latitude})}
          placeholder="8.91927"
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-map-marker-alt"></i>
        </div>
      </div>
    </div>
    {#if fieldErrors.longitude !== undefined}
      <div class="field-error">
        {$i18n.t('common.error', {message: fieldErrors.longitude})}
      </div>
    {/if}

    <div class="map mt-5">
      <SingleMap
        bind:latitude
        bind:longitude
        editable={true}
        center={location?.coordinates}
        zoom={location?.coordinates !== undefined ? 13 : undefined}
        onMarkerMove={(position) => autofill.lookUp(position)}
      />
    </div>

    <p>
      <em>
        {$i18n.t('location.prose--hint-double-click')}
      </em>
    </p>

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

    <p class="content">
      <small><em>* {$i18n.t('common.hint--required-fields')}</em></small>
    </p>
  </form>
</div>

<style>
  .field input.error {
    border: 1px solid #ff3860;
  }

  /* While loading, hide the spin buttons of number inputs, which would cover the loading spinner */
  .control.is-loading input[type='number'] {
    appearance: textfield;
  }
  .control.is-loading input[type='number']::-webkit-inner-spin-button,
  .control.is-loading input[type='number']::-webkit-outer-spin-button {
    appearance: none;
    margin: 0;
  }

  .field-error {
    color: #ff3860;
    font-size: 0.8em;
    margin-top: -12px;
    margin-bottom: 12px;
  }
</style>
