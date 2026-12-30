<!--
  @component The thresholds of a glider's next inspection. Once any threshold is reached, the
  inspection is simply due (or overdue), and the reasons are shown on hover, or below on mobile.
-->
<script lang="ts">
  import {i18n} from '#lib/i18n.ts';

  import {
    formatDueDate,
    formatFlightHours,
    formatFlightHoursFlown,
    formatInspectionSource,
    reachedStatusLabel,
    type NextInspectionView,
  } from './glider-events';

  export let inspection: NextInspectionView;
  export let today: string;

  $: source = formatInspectionSource(inspection.source, $i18n);

  // Reached thresholds, e.g. "8 months overdue" and "12 flight hours overdue"
  $: dateReached = inspection.date !== undefined && inspection.date.status !== 'upcoming';
  $: hoursReached = inspection.hours !== undefined && inspection.hours.status !== 'upcoming';
  $: reasons = [
    ...(dateReached && inspection.date !== undefined
      ? [formatDueDate(inspection.date.dueDate, today, $i18n)]
      : []),
    ...(hoursReached && inspection.hours !== undefined
      ? [formatFlightHours(inspection.hours.progress, false, $i18n)]
      : []),
  ];
</script>

{#if inspection.status !== 'upcoming'}
  <span
    class="tag"
    class:is-warning={inspection.status === 'due'}
    class:is-danger={inspection.status === 'overdue'}
    data-reached
    title={[...reasons, source].join(' · ')}
  >
    {reachedStatusLabel(inspection.status, $i18n)}
  </span>{#if hoursReached && inspection.hours?.complete === false}&nbsp;<sup>1</sup>{/if}
  <div class="is-hidden-tablet">
    <!-- Not keyed by text, which isn't unique until the translations are loaded -->
    {#each reasons as reason, i (i)}
      <div>{reason}</div>
    {/each}
  </div>
{:else}
  {#if inspection.date !== undefined}
    <div
      data-threshold="date"
      data-status={inspection.date.status}
      title="{inspection.date.dueDate} · {source}"
    >
      {formatDueDate(inspection.date.dueDate, today, $i18n)}
    </div>
  {/if}
  {#if inspection.hours !== undefined}
    <div
      data-threshold="hours"
      data-status={inspection.hours.status}
      title="{formatFlightHoursFlown(
        inspection.hours.secondsSinceInspection,
        inspection.hours.threshold,
        $i18n,
      )} · {source}"
    >
      {formatFlightHours(
        inspection.hours.progress,
        inspection.date !== undefined,
        $i18n,
      )}{#if !inspection.hours.complete}&nbsp;<sup>1</sup>{/if}
    </div>
  {/if}
{/if}
