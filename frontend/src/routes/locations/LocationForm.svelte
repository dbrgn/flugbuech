<script lang="ts">
  import {onDestroy, onMount} from 'svelte';

  import {apiPost, extractResponseError} from '#lib/api.ts';
  import {getLoginUrl} from '#lib/auth.ts';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import SingleMap from '#lib/components/SingleMap.svelte';
  import {isValidPos} from '#lib/components/map.ts';
  import {i18n} from '#lib/i18n.ts';
  import {
    lookupLocationDetails,
    type ElevationSource,
    type LocationDetails,
  } from '#lib/location-lookup.ts';
  import {addFlash, showToast} from '#lib/stores.ts';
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
  let elevation: number | null = location?.elevation ?? null;
  let latitude: number | null = location?.coordinates?.lat ?? null;
  let longitude: number | null = location?.coordinates?.lon ?? null;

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

  // Fill in the country code and elevation when the user changes the position (but not for the
  // initial position of an existing location)
  const ELEVATION_SOURCE_NAMES: Record<ElevationSource, string> = {
    swisstopo: 'swisstopo',
    mapbox: 'Mapbox',
  };
  let lookupController: AbortController | undefined;
  // The latest lookup, which never rejects. Submitting the form waits for it.
  let pendingLookup: Promise<void> | undefined;
  function fillDetailsFromPosition(position: {lng: number | null; lat: number | null}): void {
    // Cancel a pending lookup for a previous position (also if the new position is not valid,
    // e.g. when clearing the coordinates)
    lookupController?.abort();
    if (!isValidPos(position)) {
      return;
    }
    const controller = new AbortController();
    lookupController = controller;
    pendingLookup = lookUpAndFillDetails(position, controller.signal);
  }
  async function lookUpAndFillDetails(
    position: {lng: number; lat: number},
    signal: AbortSignal,
  ): Promise<void> {
    let details: LocationDetails;
    try {
      details = await lookupLocationDetails(position.lng, position.lat, signal);
    } catch (error) {
      if (signal.aborted) {
        return;
      }
      console.error('Could not look up the country code and elevation', error);
      showToast({
        message: $i18n.t('location.error--lookup-failed'),
        severity: 'warning',
        icon: 'fa-triangle-exclamation',
      });
      return;
    }
    if (signal.aborted) {
      return;
    }

    elevation = details.elevation;
    const elevationText = `${details.elevation} ${$i18n.t('common.unit--m-asl')}`;
    const source = ELEVATION_SOURCE_NAMES[details.elevationSource];
    if (details.countryCode === undefined) {
      // E.g. at sea
      showToast({
        message: $i18n.t('location.prose--lookup-success-elevation', {
          elevation: elevationText,
          source,
        }),
        severity: 'success',
        icon: 'fa-wand-magic-sparkles',
      });
      return;
    }
    countryCode = details.countryCode;
    showToast({
      message: $i18n.t('location.prose--lookup-success', {
        countryCode: details.countryCode,
        elevation: elevationText,
        source,
      }),
      severity: 'success',
      icon: 'fa-wand-magic-sparkles',
    });
  }
  onDestroy(() => lookupController?.abort());

  // Element references
  let longitudeInput: HTMLInputElement | null;
  let latitudeInput: HTMLInputElement | null;

  // Validation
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
    fieldErrors = {
      ...fieldErrors,
      elevation: elevation === null ? $i18n.t('location.error--elevation-empty') : undefined,
    };
  }
  $: reactive(validateElevation, [elevation]);
  function validateLatitude(): void {
    fieldErrors = {
      ...fieldErrors,
      latitude:
        longitude !== null && latitude === null
          ? $i18n.t('location.error--latitude-empty')
          : undefined,
    };
  }
  $: reactive(validateLatitude, [latitude, longitude]);
  function validateLongitude(): void {
    fieldErrors = {
      ...fieldErrors,
      longitude:
        latitude !== null && longitude === null
          ? $i18n.t('location.error--longitude-empty')
          : undefined,
    };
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
    // Submit the country code and elevation of the current position, e.g. when submitting right
    // after entering the coordinates. While waiting, the position may change again, which starts
    // a new lookup. (Once submitting, the form is inert, so no further lookups can start.)
    let awaitedLookup: Promise<void> | undefined;
    while (awaitedLookup !== pendingLookup) {
      awaitedLookup = pendingLookup;
      await awaitedLookup;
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
      submitting = true;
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
        {$i18n.t('common.error', {message: fieldErrors.longitude})}
      </div>
    {/if}

    <label class="label" for="country">
      {$i18n.t('location.title--country-code')} *
    </label>
    <div class="field">
      <div class="control has-icons-left">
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
      <div class="control has-icons-left">
        <input
          class="input"
          class:error={fieldErrors.elevation !== undefined}
          type="number"
          id="elevation"
          name="elevation"
          min="-200"
          max="8000"
          step="1"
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
          on:change={() => fillDetailsFromPosition({lng: longitude, lat: latitude})}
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
          on:change={() => fillDetailsFromPosition({lng: longitude, lat: latitude})}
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
        onMarkerMove={(position) => fillDetailsFromPosition(position)}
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

  .field-error {
    color: #ff3860;
    font-size: 0.8em;
    margin-top: -12px;
    margin-bottom: 12px;
  }
</style>
