<script lang="ts">
  import Flashes from '#lib/components/Flashes.svelte';
  import {i18n} from '#lib/i18n.ts';

  import {resolve} from '$app/paths';

  import GliderEventForm from '../../../../GliderEventForm.svelte';

  import type {Data} from './+page';

  export let data: Data;
</script>

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('gliders/')}>{$i18n.t('navigation.gliders')}</a></li>
    <li>
      <a href={resolve(`gliders/${data.glider.id}/`)}>
        {data.glider.name}
      </a>
    </li>
    <li class="is-active">
      <a
        href={resolve(`gliders/${data.glider.id}/events/${data.event.id}/edit/`)}
        aria-current="page"
      >
        {$i18n.t('gliderEvent.title--edit-event')}
      </a>
    </li>
  </ul>
</nav>

<Flashes />

<GliderEventForm
  glider={data.glider}
  flights={data.flights}
  defaultCurrency={data.defaultCurrency}
  event={data.event}
>
  <h2 slot="title" class="title is-2">{$i18n.t('gliderEvent.title--edit-event')}</h2>
</GliderEventForm>
