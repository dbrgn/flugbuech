<script lang="ts">
  import {onMount} from 'svelte';

  import {requireLogin} from '#lib/auth.ts';
  import Flashes from '#lib/components/Flashes.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {loginState} from '#lib/stores.ts';

  import {resolve} from '$app/paths';

  import GliderForm from '../GliderForm.svelte';

  import type {Data} from './+page';

  /** Page data from the loader, i.e. the default currency of the user */
  export let data: Data;

  onMount(() => {
    requireLogin($loginState, '/gliders/add/');
  });
</script>

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('gliders/')}>{$i18n.t('navigation.gliders')}</a></li>
    <li class="is-active">
      <a href={resolve('gliders/add/')} aria-current="page">
        {$i18n.t('glider.title--add-glider')}
      </a>
    </li>
  </ul>
</nav>

<Flashes />

<GliderForm defaultCurrency={data.defaultCurrency}>
  <h2 slot="title" class="title is-2">{$i18n.t('glider.title--add-glider')}</h2>
</GliderForm>
