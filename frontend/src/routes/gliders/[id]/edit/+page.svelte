<script lang="ts">
  import Flashes from '#lib/components/Flashes.svelte';
  import SubstitutableText from '#lib/components/SubstitutableText.svelte';
  import {i18n} from '#lib/i18n.ts';

  import {resolve} from '$app/paths';

  import GliderForm from '../../GliderForm.svelte';

  import type {Data} from './+page';

  export let data: Data;
</script>

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('gliders/')}>{$i18n.t('navigation.gliders')}</a></li>
    <li class="is-active">
      <a href={resolve(`gliders/${data.glider.id}/edit/`)} aria-current="page">
        {data.glider.manufacturer}
        {data.glider.model}
      </a>
    </li>
  </ul>
</nav>

<Flashes />

<GliderForm glider={data.glider}>
  <svelte:fragment slot="title">
    <h2 class="title is-2">
      {$i18n.t('glider.title--edit-glider', {
        manufacturer: data.glider.manufacturer,
        model: data.glider.model,
      })}
    </h2>
    <p class="notification is-info is-light history-hint">
      <i class="fa-solid fa-circle-info"></i>&nbsp;
      <SubstitutableText text={$i18n.t('glider.prose--history-hint')}>
        <a slot="1" href={resolve(`gliders/${data.glider.id}/`)} let:text>{text}</a>
      </SubstitutableText>
    </p>
  </svelte:fragment>
</GliderForm>

<style>
  .history-hint {
    margin-bottom: 1.5rem;
  }
</style>
