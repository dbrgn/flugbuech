<script lang="ts">
  import {onMount} from 'svelte';

  import {unreachable} from '#lib/assert.ts';
  import {getLoginUrl} from '#lib/auth.ts';
  import {u8aToBase64} from '#lib/base64.ts';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {flightName} from '#lib/flights.ts';
  import {formatTimeOfDay} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';
  import type {GliderId} from '#lib/ids.ts';
  import type {f64, i53, u53} from '#lib/number-types.ts';
  import {addFlash} from '#lib/stores.ts';
  import {reactive} from '#lib/svelte.ts';
  import {guardUnsavedChanges} from '#lib/unsaved-changes.ts';
  import {
    htmlToPlainText,
    receiveXContestFlight,
    type XContestImport,
  } from '#lib/xcontest-import.ts';
  import type {XContestTracktype} from '#lib/xcontest.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Glider} from '../gliders/api';

  import LocationCombobox from './LocationCombobox.svelte';
  import XContestImportNotice from './XContestImportNotice.svelte';
  import {
    processIgc,
    type Flight,
    type FlightLocation,
    addApiFlight,
    type SubmitErrorData,
    SubmitError,
    type NewApiFlight,
    editApiFlight,
  } from './api';

  // Props
  export let flight: Flight | undefined = undefined;
  export let gliders: Glider[];
  export let lastGliderId: GliderId | undefined = undefined;
  export let locations: FlightLocation[];
  export let existingFlightNumbers: i53[] = [];

  // Form values
  // Note: Values for number inputs must allow null!
  let files: FileList | undefined;
  let igcBase64: string | undefined;
  let number: f64 | null =
    flight?.number ??
    (existingFlightNumbers.length > 0 ? Math.max(...existingFlightNumbers) + 1 : null);
  let glider: GliderId | undefined = flight?.gliderId ?? lastGliderId;
  let launchAt: FlightLocation | undefined = flight?.launchAt;
  let landingAt: FlightLocation | undefined = flight?.landingAt;
  let hikeandfly: boolean = flight?.hikeandfly ?? false;
  let launchDate: string = flight?.launchDate ?? '';
  let launchTime: string = flight?.launchTime?.toISOString().slice(11, 19) ?? '';
  let landingTime: string = flight?.landingTime?.toISOString().slice(11, 19) ?? '';
  let trackDistance: string = flight?.trackDistance?.toFixed(2) ?? '';
  let xcontestTracktype: XContestTracktype | undefined = flight?.xcontestTracktype;
  let xcontestDistance: string = flight?.xcontestDistance?.toFixed(2) ?? '';
  let xcontestUrl: string = flight?.xcontestUrl ?? '';
  let comment: string = flight?.comment ?? '';
  let videoUrl: string = flight?.videoUrl ?? '';

  // Warn before leaving with unsaved changes
  const unsavedChanges = guardUnsavedChanges(() => [
    // File objects can't be serialized, so the selected file is identified by its metadata
    files?.[0] ? [files[0].name, files[0].size, files[0].lastModified] : null,
    number,
    glider,
    launchAt?.id,
    landingAt?.id,
    hikeandfly,
    launchDate,
    launchTime,
    landingTime,
    trackDistance,
    xcontestTracktype,
    xcontestDistance,
    xcontestUrl,
    comment,
    videoUrl,
  ]);

  // Validation
  const fields = [
    'number',
    'glider',
    'launchDate',
    'launchTime',
    'landingTime',
    'trackDistance',
    'xcontestDistance',
  ] as const;
  let fieldErrors: Record<(typeof fields)[number], string | undefined> = {
    number: undefined,
    glider: undefined,
    launchDate: undefined,
    launchTime: undefined,
    landingTime: undefined,
    trackDistance: undefined,
    xcontestDistance: undefined,
  };
  function validateNumber(): void {
    fieldErrors = {
      ...fieldErrors,
      number:
        number !== null && number !== flight?.number && existingFlightNumbers.includes(number)
          ? $i18n.t('flight.error--flight-number-taken')
          : undefined,
    };
  }
  $: reactive(validateNumber, [number]);
  $: gliderIds = gliders.map((g) => g.id).filter((id): id is GliderId => id !== undefined);
  function validateGlider(): void {
    fieldErrors = {
      ...fieldErrors,
      glider:
        glider !== undefined && !gliderIds.includes(glider)
          ? $i18n.t('flight.error--unknown-glider')
          : undefined,
    };
  }
  $: reactive(validateGlider, [glider]);
  function validateDatesAndTimes(): void {
    // A date is required as soon as a launch or landing time is set
    fieldErrors = {
      ...fieldErrors,
      launchDate:
        launchDate === '' && (launchTime !== '' || landingTime !== '')
          ? $i18n.t('flight.error--date-empty')
          : undefined,
    };
  }
  $: reactive(validateDatesAndTimes, [launchDate, launchTime, landingTime]);
  function validateTrackDistance(): void {
    // TODO: Create proper NumberInput component
    const distanceRe = /^[0-9]+(\.[0-9]+)?$/u;
    trackDistance = trackDistance.replace(',', '.');
    fieldErrors = {
      ...fieldErrors,
      trackDistance:
        trackDistance === '' || trackDistance.match(distanceRe)
          ? undefined
          : $i18n.t('flight.error--invalid-distance'),
    };
  }
  $: reactive(validateTrackDistance, [trackDistance]);
  function validateXContestDistance(): void {
    // TODO: Create proper NumberInput component
    const distanceRe = /^[0-9]+(\.[0-9]+)?$/u;
    xcontestDistance = xcontestDistance.replace(',', '.');
    fieldErrors = {
      ...fieldErrors,
      xcontestDistance:
        xcontestDistance === '' || xcontestDistance.match(distanceRe)
          ? undefined
          : $i18n.t('flight.error--invalid-distance'),
    };
  }
  $: reactive(validateXContestDistance, [xcontestDistance]);
  function validateAll(): void {
    validateNumber();
    validateGlider();
    validateDatesAndTimes();
    validateTrackDistance();
    validateXContestDistance();
  }
  function resetErrors(): void {
    for (const field of fields) {
      fieldErrors[field] = undefined;
    }
  }

  // Flight duration display
  let flightDuration: string | undefined;
  /** Minutes since midnight of a time ("hh:mm" or "hh:mm:ss"), or undefined if it's empty. */
  function minutesOfDay(time: string): u53 | undefined {
    const [hour, minute] = time.split(':').map((v) => parseInt(v));
    return hour === undefined || minute === undefined ? undefined : hour * 60 + minute;
  }
  function recalculateDuration(): void {
    const launch = minutesOfDay(launchTime);
    const landing = minutesOfDay(landingTime);
    if (launch !== undefined && landing !== undefined) {
      let duration = landing - launch;
      if (duration < 0) {
        duration += 1440;
      }
      const hours = Math.floor(duration / 60);
      const minutes = (duration % 60).toString().padStart(2, '0');
      flightDuration = `+${hours}:${minutes}`;
    } else {
      flightDuration = undefined;
    }
  }
  $: reactive(recalculateDuration, [launchTime, landingTime]);

  // Error handling
  let submitEnabled = true;
  let submitting = false; // While submitting, the form is not editable, so that no edits are lost by the redirect
  let submitError: SubmitErrorData | undefined;

  // Form submission
  async function submitForm(): Promise<void> {
    submitEnabled = false;

    // Validate
    validateAll();
    const allFieldsValid = Object.values(fieldErrors).every((error) => error === undefined);
    if (!allFieldsValid) {
      console.warn('Some fields are not valid, not submitting form');
      setTimeout(() => (submitEnabled = true), 200);
      return;
    }

    // Submit flight to API
    console.log(flight === undefined ? 'Sending new flight to API' : 'Updating flight via API');
    const flightData: NewApiFlight = {
      number: number ?? undefined,
      glider,
      launchSite: launchAt?.id,
      landingSite: landingAt?.id,
      launchDate: launchDate === '' ? undefined : launchDate,
      launchTime: launchTime === '' ? undefined : launchTime,
      landingTime: landingTime === '' ? undefined : landingTime,
      hikeandfly,
      trackDistance: trackDistance === '' ? undefined : parseFloat(trackDistance),
      xcontestTracktype,
      xcontestDistance: xcontestDistance === '' ? undefined : parseFloat(xcontestDistance),
      xcontestUrl: xcontestUrl === '' ? undefined : xcontestUrl,
      comment,
      videoUrl: videoUrl === '' ? undefined : videoUrl,
      igcData: igcBase64,
    };
    submitting = true;
    try {
      try {
        if (flight === undefined) {
          await addApiFlight(flightData);
        } else {
          await editApiFlight(flight.id, flightData);
        }
      } catch (error) {
        if (error instanceof SubmitError) {
          submitError = error.data;
        } else {
          submitError = {
            type: 'api-error',
            message: `${$i18n.t('common.error--api-error')}: ${error}`,
          };
        }
        return;
      }
      addFlash({
        message:
          flight === undefined
            ? $i18n.t('flight.prose--add-success')
            : $i18n.t('flight.prose--update-success', {
                flight: flightName({id: flight.id, number: flightData.number}, $i18n),
              }),
        severity: 'success',
        icon: 'fa-circle-check',
      });
      unsavedChanges.markSaved();
      await goto(resolve('flights/'));
    } finally {
      submitting = false;
      submitEnabled = true;

      // If the submission failed, the form stays open
      if (submitError !== undefined && pendingXContestFlight !== undefined) {
        fillInXContestFlight(pendingXContestFlight);
        pendingXContestFlight = undefined;
      }
    }
  }

  // The IGC file that is currently being processed. Submitting is not possible while processing,
  // so that the request includes the IGC file and the values derived from it.
  let processingIgcFile: File | undefined;

  // Discard the encoded IGC file and any pending processing, so that a late processing result
  // is ignored and no IGC file is submitted.
  function discardIgcData(): void {
    processingIgcFile = undefined;
    igcBase64 = undefined;
  }

  // Handle file uploads
  async function onFileInputChange(): Promise<void> {
    // Ensure that file is present
    const file = files?.[0];
    if (file === undefined) {
      discardIgcData();
      return;
    }

    // Only process IGC files
    if (!file.name.toLocaleLowerCase().endsWith('.igc')) {
      alert($i18n.t('flight.error--not-igc', {name: file.name}));
      files = undefined;
      discardIgcData();
      return;
    }

    console.log('Submitting IGC data');
    discardIgcData();
    processingIgcFile = file;
    try {
      const igcMetadata = await processIgc(file);

      // Ignore the result if another file was selected in the meantime
      if (processingIgcFile !== file) {
        return;
      }

      // Determine flight date
      if (igcMetadata.dateYmd) {
        if (launchDate === '') {
          const y = igcMetadata.dateYmd[0].toString();
          const m = igcMetadata.dateYmd[1].toString().padStart(2, '0');
          const d = igcMetadata.dateYmd[2].toString().padStart(2, '0');
          launchDate = `${y}-${m}-${d}`;
        }
      }

      // Determine launch and landing time
      if (launchTime === '' && igcMetadata.launch?.timeHms !== undefined) {
        launchTime = formatTimeOfDay(igcMetadata.launch.timeHms);
      }
      if (landingTime === '' && igcMetadata.landing?.timeHms !== undefined) {
        landingTime = formatTimeOfDay(igcMetadata.landing.timeHms);
      }

      // Determine launch and landing sites
      if (launchAt === undefined && igcMetadata.launch?.locationId !== undefined) {
        launchAt = locations.find((value) => value.id === igcMetadata.launch?.locationId);
      }
      if (landingAt === undefined && igcMetadata.landing?.locationId !== undefined) {
        landingAt = locations.find((value) => value.id === igcMetadata.landing?.locationId);
      }

      // Determine track distance
      if (trackDistance === '') {
        trackDistance = igcMetadata.trackDistance.toFixed(2);
      }

      // Because multipart form submissions suck, we convert the file to base64 and later submit
      // it as text. Not nice either, but at least allows us to use regular form parsing. And
      // because we want to store the file in the database, we can't stream it to disk anyways.
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (processingIgcFile !== file) {
        return;
      }
      igcBase64 = u8aToBase64(bytes, {urlSafe: true, noPad: true});
    } catch (e) {
      if (processingIgcFile === file) {
        alert($i18n.t('flight.error--could-not-process-igc', {message: `${e}`}));
      }
    } finally {
      if (processingIgcFile === file) {
        processingIgcFile = undefined;
      }
    }
  }
  $: reactive(() => void onFileInputChange(), [files]);

  // File drop target
  let dragFileOverlayVisible = false;
  function setUpDropTarget(): void {
    function onDragOver(e: DragEvent) {
      e.stopPropagation();
      e.preventDefault();
      dragFileOverlayVisible = true;
    }

    function onDragLeave(e: DragEvent) {
      e.stopPropagation();
      e.preventDefault();
      dragFileOverlayVisible = false;
    }

    function onDrop(e: DragEvent) {
      e.stopPropagation();
      e.preventDefault();
      onDragLeave(e);
      if (submitting) {
        // Ignore dropped files while submitting, the form must not change during submission
        return;
      }
      const droppedFiles = e.dataTransfer?.files;
      if (droppedFiles === undefined || droppedFiles.length === 0) {
        // Something else was dropped, e.g. text or a link. Keep the selected file.
        return;
      }
      files = droppedFiles;
    }

    const body = document.querySelector('body');
    if (body !== null) {
      body.addEventListener('dragover', onDragOver);
      body.addEventListener('dragenter', onDragOver);
      body.addEventListener('dragleave', onDragLeave);
      body.addEventListener('dragend', onDragLeave);
      body.addEventListener('drop', onDrop);
    }
  }

  // Import from XContest
  let xcontestImportStatus: 'loading' | XContestImport['result'] | undefined;

  // A flight from XContest that arrived during a submission
  let pendingXContestFlight: XContestImport | undefined;

  // Fill in a flight from XContest. Values that were already entered are kept.
  function fillInXContestFlight(imported: XContestImport): void {
    if (submitting) {
      // The form must not change during submission
      pendingXContestFlight = imported;
      return;
    }
    if (xcontestUrl === '') {
      xcontestUrl = imported.url ?? '';
    }
    if (xcontestTracktype === undefined) {
      xcontestTracktype = imported.tracktype;
    }
    if (xcontestDistance === '') {
      xcontestDistance = imported.distance?.toFixed(2) ?? '';
    }
    if (comment === '' && imported.commentHtml !== undefined) {
      comment = htmlToPlainText(imported.commentHtml);
    }
    if (files?.[0] === undefined && imported.igcFile !== undefined) {
      // Select the file as if the user had done it, a file list can only be created this way
      const dataTransfer = new DataTransfer();
      dataTransfer.items.add(imported.igcFile);
      files = dataTransfer.files;
    }
    xcontestImportStatus = imported.result;
  }

  onMount(() => {
    // Reset field errors, so user is not greeted with errors on page load
    resetErrors();

    // Set up drag & drop handling for flights that don't yet have an IGC file
    if (flight === undefined || !flight.hasIgc) {
      setUpDropTarget();
    }

    // Receive the flight if the form was opened by the XContest bookmarklet
    if (flight === undefined) {
      return receiveXContestFlight({
        onLoading: () => (xcontestImportStatus = 'loading'),
        onFlight: fillInXContestFlight,
      });
    }
    return undefined;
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
        href={getLoginUrl(flight === undefined ? '/flights/' : `/flights/${flight.id}/edit/`)}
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
    message={flight === undefined
      ? $i18n.t('flight.error--add-error', {message: submitError.message})
      : $i18n.t('flight.error--update-error', {message: submitError.message})}
    showClose={true}
    on:closed={() => (submitError = undefined)}
  />
{:else if submitError !== undefined}
  {unreachable(submitError)}
{/if}

<slot name="title" />

<slot name="intro" />

{#if xcontestImportStatus !== undefined}
  <XContestImportNotice status={xcontestImportStatus} />
{/if}

<div class="spaced-headers">
  <form
    method="post"
    inert={submitting}
    on:submit={(event) => {
      event.preventDefault();
      void submitForm();
    }}
  >
    <h3 class="title is-4">{$i18n.t('flight.title--basic-information')}</h3>

    <label class="label" for="igcFile">
      {$i18n.t('flight.title--igc-flight-recording')}
    </label>
    {#if flight?.hasIgc}
      <p class="content">
        <em>
          {$i18n.t('flight.prose--igc-already-uploaded')}
        </em>
      </p>
    {:else}
      <div class="field">
        <div class="file has-name">
          <label class="file-label">
            <input id="igcFile" type="file" class="file-input" accept=".igc" bind:files />
            <span class="file-cta">
              <span class="file-icon">
                <i class="fa-solid fa-upload"></i>
              </span>
              <span class="file-label">
                {$i18n.t('flight.prose--click-to-upload-igc')}
              </span>
            </span>
            <span class="file-name">
              {files?.[0]?.name ?? $i18n.t('flight.prose--no-file-selected')}
            </span>
          </label>
        </div>
      </div>
    {/if}

    <label class="label" for="number">
      {$i18n.t('flight.title--flight-number')}
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          id="number"
          type="number"
          class="input"
          class:error={fieldErrors.number !== undefined}
          step="1"
          bind:value={number}
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-list-ol"></i>
        </div>
        {#if existingFlightNumbers.length > 0}
          <p class="formhint">
            {$i18n.t('flight.prose--hint-highest-flight-number', {
              number: Math.max(...existingFlightNumbers),
            })}
          </p>
        {/if}
      </div>
    </div>
    {#if fieldErrors.number !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.number})}</div>
    {/if}

    <label class="label" for="glider">{$i18n.t('flight.title--glider')}</label>
    <div class="field">
      <div class="control is-expanded has-icons-left">
        <div class="select is-fullwidth">
          <select id="glider" class:error={fieldErrors.glider !== undefined} bind:value={glider}>
            <option value={undefined}></option>
            {#each gliders as g (g.id)}
              <option value={g.id}>{g.name}</option>
            {/each}
          </select>
          <div class="icon is-small is-left">
            <i class="fa-solid fa-parachute-box"></i>
          </div>
        </div>
      </div>
    </div>
    {#if fieldErrors.glider !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.glider})}</div>
    {/if}

    <h3 class="title is-4">{$i18n.t('flight.title--launch-landing')}</h3>

    <div class="columns">
      <div class="column">
        <label class="label" for="launchSite">
          {$i18n.t('flight.title--launch-site')}
        </label>
        <LocationCombobox
          id="launchSite"
          {locations}
          bind:selected={launchAt}
          icon="fa-plane-departure"
        />
        <label class="checkbox">
          <input type="checkbox" id="hikeandfly" bind:checked={hikeandfly} />
          Hike &amp; Fly
        </label>
      </div>

      <div class="column">
        <label class="label" for="landingSite">{$i18n.t('flight.title--landing-site')}</label>
        <LocationCombobox
          id="landingSite"
          {locations}
          bind:selected={landingAt}
          icon="fa-plane-arrival"
        />
      </div>
    </div>

    <div class="columns">
      <div class="column">
        <label class="label" for="launchDate">
          {$i18n.t('flight.title--launch-date')}
        </label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              id="launchDate"
              type="date"
              class="input"
              class:error={fieldErrors.launchDate !== undefined}
              bind:value={launchDate}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-calendar-alt"></i>
            </div>
          </div>
        </div>
        {#if fieldErrors.launchDate !== undefined}
          <div class="field-error">
            {$i18n.t('common.error', {message: fieldErrors.launchDate})}
          </div>
        {/if}
      </div>
      <div class="column">
        <label class="label" for="launchTime">
          {$i18n.t('flight.title--launch-time')} (UTC)
        </label>
        <div class="field">
          <div class="control has-icons-left">
            <input
              id="launchTime"
              type="time"
              class="input"
              step="60"
              class:error={fieldErrors.launchTime !== undefined}
              bind:value={launchTime}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-clock"></i>
            </div>
          </div>
        </div>
        {#if fieldErrors.launchTime !== undefined}
          <div class="field-error">
            {$i18n.t('common.error', {message: fieldErrors.launchTime})}
          </div>
        {/if}
      </div>

      <div class="column">
        <label class="label" for="landingTime">
          {$i18n.t('flight.title--landing-time')} (UTC)
        </label>
        <div class="field has-addons">
          <div class="control is-expanded has-icons-left">
            <input id="landingTime" type="time" class="input" step="60" bind:value={landingTime} />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-clock"></i>
            </div>
          </div>
          <p class="control" class:is-hidden={flightDuration === undefined}>
            <span class="button is-static">{flightDuration}</span>
          </p>
        </div>
        {#if fieldErrors.landingTime !== undefined}
          <div class="field-error">
            {$i18n.t('common.error', {message: fieldErrors.landingTime})}
          </div>
        {/if}
      </div>
    </div>

    <h3 class="title is-4">
      {$i18n.t('flight.title--gps-track')}
    </h3>

    <label class="label" for="trackDistance">
      {$i18n.t('flight.title--gps-track-distance')}
    </label>
    <div class="field has-addons">
      <div class="control is-expanded has-icons-left">
        <input
          id="trackDistance"
          type="text"
          class="input"
          class:error={fieldErrors.trackDistance !== undefined}
          bind:value={trackDistance}
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-ruler"></i>
        </div>
      </div>
      <p class="control">
        <span class="button is-static">km</span>
      </p>
    </div>
    {#if fieldErrors.trackDistance !== undefined}
      <div class="field-error">{$i18n.t('common.error', {message: fieldErrors.trackDistance})}</div>
    {/if}

    <h3 class="title is-4">{$i18n.t('flight.title--xcontest')}</h3>

    <div class="columns">
      <div class="column">
        <label class="label" for="xcontestTracktype">
          {$i18n.t('flight.title--xcontest-track-type')}
        </label>
        <div class="field">
          <div class="control is-expanded has-icons-left">
            <div class="select is-fullwidth">
              <select id="xcontestTracktype" bind:value={xcontestTracktype}>
                <option value={undefined}></option>
                <option value="free_flight">
                  {$i18n.t('common.xcontest--free-flight')}
                </option>
                <option value="flat_triangle">
                  {$i18n.t('common.xcontest--flat-triangle')}
                </option>
                <option value="fai_triangle">
                  {$i18n.t('common.xcontest--fai-triangle')}
                </option>
              </select>
              <div class="icon is-small is-left">
                <i class="fa-solid fa-globe-americas"></i>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div class="column">
        <label class="label" for="xcontestDistance">
          {$i18n.t('flight.title--xcontest-scored-distance')}
        </label>
        <div class="field has-addons">
          <div class="control is-expanded has-icons-left">
            <input
              id="xcontestDistance"
              type="text"
              class="input"
              class:error={fieldErrors.xcontestDistance !== undefined}
              bind:value={xcontestDistance}
            />
            <div class="icon is-small is-left">
              <i class="fa-solid fa-ruler"></i>
            </div>
          </div>
          <p class="control">
            <span class="button is-static">km</span>
          </p>
        </div>
        {#if fieldErrors.xcontestDistance !== undefined}
          <div class="field-error">
            {$i18n.t('common.error', {message: fieldErrors.xcontestDistance})}
          </div>
        {/if}
      </div>
    </div>

    <label class="label" for="xcontestUrl">
      {$i18n.t('flight.title--xcontest-url')}
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          type="url"
          pattern="https?://.*"
          id="xcontestUrl"
          placeholder="https://www.xcontest.org/..."
          bind:value={xcontestUrl}
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-link"></i>
        </div>
      </div>
    </div>

    <h3 class="title is-4">
      {$i18n.t('flight.title--other')}
    </h3>

    <label class="label" for="comment">
      {$i18n.t('flight.title--comment')}
    </label>
    <div class="field">
      <div class="control">
        <textarea
          class="textarea"
          id="comment"
          placeholder={$i18n.t('flight.prose--describe-flight')}
          bind:value={comment}></textarea>
      </div>
    </div>

    <label class="label" for="videoUrl">
      {$i18n.t('flight.title--video-url')}
    </label>
    <div class="field">
      <div class="control has-icons-left">
        <input
          class="input"
          type="url"
          pattern="https?://.*"
          id="videoUrl"
          placeholder="https://www.youtube.com/..."
          bind:value={videoUrl}
        />
        <div class="icon is-small is-left">
          <i class="fa-solid fa-film"></i>
        </div>
      </div>
    </div>

    <div class="content control submitcontrols">
      <button
        class="button is-primary"
        class:is-loading={submitting || processingIgcFile !== undefined}
        disabled={!submitEnabled || processingIgcFile !== undefined}
        type="submit"
      >
        {$i18n.t('common.action--submit')}
      </button>
    </div>
  </form>
</div>

<div class="drag-file-overlay" class:is-hidden={!dragFileOverlayVisible}>
  <div>{$i18n.t('flight.prose--drop-file-to-process')}</div>
</div>

<style>
  .field input.error,
  .field select.error {
    border: 1px solid #ff3860;
  }

  .field-error {
    color: #ff3860;
    font-size: 0.8em;
    margin-top: -12px;
    margin-bottom: 12px;
  }

  .drag-file-overlay {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 9999;
    background-color: rgba(0, 0, 0, 0.7);
  }

  .drag-file-overlay div {
    text-align: center;
    color: white;
    font-size: 4em;
    position: relative;
    padding-top: 0;
    top: 50%;
    transform: translatey(-50%);
  }
</style>
