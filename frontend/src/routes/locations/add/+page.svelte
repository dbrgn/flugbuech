<script lang="ts">
  import {onMount} from 'svelte';

  import {requireLogin} from '#lib/auth.ts';
  import Flashes from '#lib/components/Flashes.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {loginState} from '#lib/stores.ts';

  import {resolve} from '$app/paths';

  import LocationForm from '../LocationForm.svelte';

  onMount(() => {
    requireLogin($loginState, '/locations/add/');
  });
</script>

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('/locations/')}>{$i18n.t('navigation.locations')}</a></li>
    <li class="is-active">
      <a href={resolve('/locations/add/')} aria-current="page">Add Location</a>
    </li>
  </ul>
</nav>

<Flashes />

<LocationForm>
  <h2 slot="title" class="title is-2">Add Location</h2>
</LocationForm>
