<script lang="ts">
  import {isHttpError} from '@sveltejs/kit';

  import type {ApiSuccessOrError} from '#lib/api.ts';
  import CurrencySelect from '#lib/components/CurrencySelect.svelte';
  import Flashes from '#lib/components/Flashes.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import SubstitutableText from '#lib/components/SubstitutableText.svelte';
  import {i18n} from '#lib/i18n.ts';

  import {refreshAll} from '$app/navigation';
  import {resolve} from '$app/paths';

  import type {Data} from './+page';
  import {apiSetMissingCostCurrencies, apiUpdateProfile} from './api';

  export let data: Data;

  let flashes: Flashes;

  // Error handling
  let errorModal: {type: 'api-error'; message: string} | undefined;

  /** Selected currency that is not saved yet */
  let pendingCurrency: string | undefined;
  let defaultCurrency: string | undefined;
  $: defaultCurrency = pendingCurrency ?? data.profile.defaultCurrency;

  let settingMissingCurrencies = false;

  /**
   * Send a change to the API, then reload the profile. If it fails, show an error that starts with
   * the given description.
   */
  async function saveChange(
    request: Promise<ApiSuccessOrError>,
    errorDescription: string,
  ): Promise<void> {
    try {
      const result = await request;
      if (result.success) {
        await refreshAll();
        return;
      }
      errorModal = {
        type: 'api-error',
        message: `${errorDescription}: ${result.errorReason} (${result.errorDescription})`,
      };
    } catch (error) {
      console.error('Profile update error', error);
      const message = isHttpError(error) ? error.body.message : String(error);
      errorModal = {type: 'api-error', message: `${errorDescription}: ${message}`};
    }
  }

  async function updateNewsOptIn(newsOptIn: boolean): Promise<void> {
    await saveChange(apiUpdateProfile({newsOptIn}), 'Failed to change news status');
  }

  async function updateDefaultCurrency(currency: string | undefined): Promise<void> {
    const alreadySaving = pendingCurrency !== undefined;
    pendingCurrency = currency;
    if (alreadySaving) {
      return;
    }

    // Selecting by keyboard can change the currency several times in a row. Save one at a time, so
    // that the last one wins.
    while (pendingCurrency !== undefined) {
      const savingCurrency: string = pendingCurrency;
      await saveChange(
        apiUpdateProfile({defaultCurrency: savingCurrency}),
        'Failed to change default currency',
      );
      if (pendingCurrency === savingCurrency) {
        pendingCurrency = undefined;
      }
    }
  }

  async function setMissingCostCurrencies(currency: string): Promise<void> {
    settingMissingCurrencies = true;
    await saveChange(apiSetMissingCostCurrencies(currency), 'Failed to set currency of costs');
    settingMissingCurrencies = false;
  }
</script>

{#if errorModal?.type === 'api-error'}
  <MessageModal
    type="error"
    title={$i18n.t('common.error--api-error')}
    message={errorModal.message}
    showClose={true}
    on:closed={() => (errorModal = undefined)}
  />
{/if}

<nav class="breadcrumb" aria-label="breadcrumbs">
  <ul>
    <li><a href={resolve('/')}>{$i18n.t('navigation.home')}</a></li>
    <li class="is-active">
      <a href={resolve('profile/')} aria-current="page">{$i18n.t('navigation.profile')}</a>
    </li>
  </ul>
</nav>

<Flashes bind:this={flashes} />

<h2 class="title is-2">{$i18n.t('navigation.profile')}</h2>

<p class="block">
  <SubstitutableText text={$i18n.t('profile.prose--welcome')}>
    <strong slot="1">{data.profile.username}</strong>
  </SubstitutableText>
</p>

<p class="block">
  <SubstitutableText text={$i18n.t('profile.prose--change-password')}>
    <a slot="1" href={resolve('auth/password/change/')} let:text>{text}</a>
  </SubstitutableText>
</p>

<div class="block">
  <h3 class="title is-4">{$i18n.t('profile.title--user-info')}</h3>
  <table class="table is-hoverable">
    <tbody>
      <tr>
        <th>{$i18n.t('profile.title--username')}</th>
        <td>{data.profile.username}</td>
      </tr>
      <tr>
        <th>{$i18n.t('profile.title--email')}</th>
        <td>{data.profile.email}</td>
      </tr>
      <tr>
        <th>{$i18n.t('profile.title--registered-since')}</th>
        <td>{data.profile.signedUp}</td>
      </tr>
    </tbody>
  </table>
</div>

<div class="block">
  <h3 class="title is-4">
    <label for="defaultCurrency">{$i18n.t('profile.title--default-currency')}</label>
  </h3>

  <p class="block">{$i18n.t('profile.prose--default-currency')}</p>

  <div class="block default-currency">
    <CurrencySelect
      id="defaultCurrency"
      clearable={false}
      onSelect={updateDefaultCurrency}
      bind:value={defaultCurrency}
    />
  </div>

  {#if data.profile.defaultCurrency !== undefined && data.profile.costsWithoutCurrency > 0}
    {@const currency = data.profile.defaultCurrency}
    <p class="block">
      {$i18n.t('profile.prose--costs-without-currency', {count: data.profile.costsWithoutCurrency})}
    </p>
    <button
      class="button is-primary"
      disabled={settingMissingCurrencies}
      on:click={() => setMissingCostCurrencies(currency)}
    >
      {$i18n.t('profile.button--set-missing-cost-currencies', {currency})}
    </button>
  {/if}
</div>

<div class="block">
  <h3 class="title is-4">{$i18n.t('profile.title--news')}</h3>

  <article class="message is-info">
    <div class="message-body">
      {$i18n.t('profile.prose--news')}
    </div>
  </article>

  <div class="content">
    <p>
      {#if data.profile.newsOptIn}
        <SubstitutableText text={$i18n.t('profile.newsletter-allowed')}>
          <strong slot="1" let:text>{text}</strong>
        </SubstitutableText>
      {:else}
        <SubstitutableText text={$i18n.t('profile.newsletter-disallowed')}>
          <strong slot="1" let:text>{text}</strong>
        </SubstitutableText>{/if}
    </p>
  </div>

  <div class="block">
    <button
      class="button"
      class:is-warning={data.profile.newsOptIn}
      class:is-primary={!data.profile.newsOptIn}
      on:click={() => updateNewsOptIn(!data.profile.newsOptIn)}
    >
      {data.profile.newsOptIn
        ? $i18n.t('profile.newsletter-unsubscribe')
        : $i18n.t('profile.newsletter-subscribe')}
    </button>
  </div>
</div>

<style>
  .default-currency {
    max-width: 24rem;
  }
</style>
