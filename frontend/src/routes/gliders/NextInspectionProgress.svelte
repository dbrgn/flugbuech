<!--
  @component The thresholds of a glider's next inspection as progress bars, for time and (if
  set) flight hours since the inspection.
-->
<script lang="ts">
  import {i18n} from '#lib/i18n.ts';

  import {
    formatDueDate,
    formatFlightHours,
    formatFlightHoursFlown,
    formatInspectionSource,
    getTimeProgress,
    type NextInspectionView,
    type ThresholdStatus,
  } from './glider-events';

  export let inspection: NextInspectionView;
  export let today: string;

  const STATUS_CLASSES: Record<ThresholdStatus, string> = {
    upcoming: 'is-info',
    due: 'is-warning',
    overdue: 'is-danger',
  };

  $: source = formatInspectionSource(inspection.source, $i18n);

  // E.g. "58 of 50 flight hours flown · 8 flight hours overdue"
  $: hoursText =
    inspection.hours === undefined
      ? ''
      : [
          formatFlightHoursFlown(
            inspection.hours.secondsSinceInspection,
            inspection.hours.threshold,
            $i18n,
          ),
          ...(inspection.hours.status === 'upcoming'
            ? []
            : [formatFlightHours(inspection.hours.progress, false, $i18n)]),
        ].join(' · ');
</script>

{#if inspection.date !== undefined}
  {@const progress = getTimeProgress(inspection.source.eventDate, inspection.date.dueDate, today)}
  <div class="threshold" data-threshold="date" data-status={inspection.date.status}>
    <div class="threshold-label">
      <span class="threshold-title">{$i18n.t('gliders.inspection--time')}</span>
      <span title="{inspection.date.dueDate} · {source}">
        {formatDueDate(inspection.date.dueDate, today, $i18n)}
      </span>
    </div>
    <progress
      class="progress is-small {STATUS_CLASSES[inspection.date.status]}"
      value={progress}
      max="1"
      aria-label={$i18n.t('gliders.inspection--time')}
    >
      {Math.round(progress * 100)}%
    </progress>
  </div>
{/if}
{#if inspection.hours !== undefined}
  <div class="threshold" data-threshold="hours" data-status={inspection.hours.status}>
    <div class="threshold-label">
      <span class="threshold-title">{$i18n.t('glider.title--flight-hours')}</span>
      <span title={source}>
        {hoursText}{#if !inspection.hours.complete}&nbsp;<sup>1</sup>{/if}
      </span>
    </div>
    <progress
      class="progress is-small {STATUS_CLASSES[inspection.hours.status]}"
      value={Math.min(inspection.hours.secondsSinceInspection, inspection.hours.threshold * 3600)}
      max={inspection.hours.threshold * 3600}
      aria-label={$i18n.t('glider.title--flight-hours')}
    >
      {Math.round(
        (inspection.hours.secondsSinceInspection / (inspection.hours.threshold * 3600)) * 100,
      )}%
    </progress>
  </div>
{/if}

<style>
  .threshold {
    max-width: 26rem;
  }

  .threshold + .threshold {
    margin-top: 0.75rem;
  }

  /* If the text doesn't fit next to the title, it wraps below it, still right-aligned */
  .threshold-label {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    column-gap: 1rem;
  }

  .threshold-label > :last-child {
    margin-left: auto;
    text-align: right;
  }

  .threshold-title {
    font-size: 0.85em;
    font-weight: 600;
    color: var(--bulma-text-weak);
  }

  .threshold .progress {
    margin-top: 0.25rem;
    margin-bottom: 0;
  }
</style>
