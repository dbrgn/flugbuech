<script lang="ts">
  import {onMount} from 'svelte';

  import {requireLogin} from '#lib/auth.ts';
  import SubstitutableText from '#lib/components/SubstitutableText.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {loginState} from '#lib/stores.ts';
  import {createBookmarkletUrl} from '#lib/xcontest-bookmarklet.ts';

  import {resolve} from '$app/paths';

  const bookmarkletUrl = $derived(
    createBookmarkletUrl({
      addUrl: new URL(resolve('flights/add/'), location.origin).href,
      notFlightPage: $i18n.t('xcontest-import.bookmark--not-flight-page'),
      popupBlocked: $i18n.t('xcontest-import.bookmark--popup-blocked'),
    }),
  );

  let showDragHint = $state(false);

  function onBookmarkletClick(event: MouseEvent): void {
    event.preventDefault();
    showDragHint = true;
  }

  onMount(() => {
    requireLogin($loginState, '/flights/import/xcontest/');
  });
</script>

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li><a href={resolve('flights/')}>{$i18n.t('navigation.flights')}</a></li>
    <li class="is-active">
      <a href={resolve('flights/import/xcontest/')} aria-current="page">
        {$i18n.t('flights.action--import-xcontest')}
      </a>
    </li>
  </ul>
</nav>

<h2 class="title is-2">{$i18n.t('xcontest-import.title--import')}</h2>

<p class="content">{$i18n.t('xcontest-import.prose--intro')}</p>

<h3 class="title is-4">{$i18n.t('xcontest-import.title--install')}</h3>

<div class="content">
  <ol>
    <li>
      <SubstitutableText text={$i18n.t('xcontest-import.prose--install-1')}>
        <kbd slot="1" let:text>{text}</kbd>
        <kbd slot="2" let:text>{text}</kbd>
      </SubstitutableText>
    </li>
    <li>
      <p>{$i18n.t('xcontest-import.prose--install-2')}</p>
      <!-- eslint-disable svelte/no-navigation-without-resolve -- Not a link to a page -->
      <a
        href={bookmarkletUrl}
        class="button is-primary"
        data-testid="xcontest-bookmarklet"
        onclick={onBookmarkletClick}
      >
        {$i18n.t('xcontest-import.bookmark--name')}
      </a>
      <!-- eslint-enable svelte/no-navigation-without-resolve -->
      <p class="mt-2" role="status">
        {#if showDragHint}{$i18n.t('xcontest-import.prose--drag-hint')}{/if}
      </p>
    </li>
  </ol>
</div>

<h3 class="title is-4">{$i18n.t('xcontest-import.title--use')}</h3>

<div class="content">
  <ol>
    <li>
      <SubstitutableText text={$i18n.t('xcontest-import.prose--use-1')}>
        <a slot="1" href="https://www.xcontest.org/" let:text>{text}</a>
      </SubstitutableText>
    </li>
    <li>{$i18n.t('xcontest-import.prose--use-2')}</li>
    <li>{$i18n.t('xcontest-import.prose--use-3')}</li>
    <li>{$i18n.t('xcontest-import.prose--use-4')}</li>
  </ol>
</div>

<h3 class="title is-4">{$i18n.t('xcontest-import.title--why')}</h3>

<p class="content">{$i18n.t('xcontest-import.prose--why')}</p>

<h3 class="title is-4">{$i18n.t('xcontest-import.title--broken')}</h3>

<p class="content">
  <SubstitutableText text={$i18n.t('xcontest-import.prose--broken')}>
    <a slot="1" href="https://github.com/dbrgn/flugbuech/issues" let:text>{text}</a>
  </SubstitutableText>
</p>
