<script lang="ts">
  import {ensureError} from '#lib/assert.ts';
  import Flashes from '#lib/components/Flashes.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import SubstitutableText from '#lib/components/SubstitutableText.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash, refreshLoginState} from '#lib/stores.ts';
  import {sanitizeRedirectPath} from '#lib/urls.ts';

  import {goto} from '$app/navigation';
  import {resolve} from '$app/paths';
  import {page} from '$app/state';

  import {apiLogin} from './api';

  // Form values
  let username: string;
  let password: string;

  // Element bindings
  let flashes: Flashes;

  // Error handling
  let submitEnabled = true;
  let submitError: {type: 'api-error'; message: string} | undefined;

  async function submitForm(): Promise<void> {
    submitEnabled = false;

    // Send login request to API
    let success;
    try {
      success = (await apiLogin(username, password)).success;
    } catch (error) {
      submitError = {
        type: 'api-error',
        message: ensureError(error).message,
      };
      submitEnabled = true;
      return;
    }

    if (success) {
      // Login successful! Add flash.
      addFlash({
        message: $i18n.t('auth.prose--logged-in'),
        severity: 'success',
        icon: 'fa-circle-check',
      });

      // Refresh login state
      refreshLoginState();

      // Redirect to home or to requested page. If the requested page is not an app route,
      // goto() rejects, so fall back to home.
      // eslint-disable-next-line svelte/no-navigation-without-resolve -- Redirect target is a runtime path from the query string
      goto(sanitizeRedirectPath(page.url.searchParams.get('redirect'), '/')).catch(() =>
        goto(resolve('/')),
      );
    } else {
      // Login failed
      addFlash({
        message: $i18n.t('auth.error--login-failed'),
        severity: 'error',
        icon: 'fa-circle-exclamation',
      });
      flashes.update(true);
      password = '';
    }

    submitEnabled = true;
  }
</script>

{#if submitError?.type === 'api-error'}
  <MessageModal
    type="error"
    title={$i18n.t('common.error--api-error')}
    message={submitError.message}
    showClose={true}
    on:closed={() => (submitError = undefined)}
  />
{/if}

<Flashes bind:this={flashes} />

<h2 class="title is-size-2">{$i18n.t('navigation.login')}</h2>

<form
  method="post"
  on:submit={(event) => {
    event.preventDefault();
    void submitForm();
  }}
>
  <div class="field">
    <label class="label" for="username">{$i18n.t('auth.title--username')}</label>
    <div class="control has-icons-left">
      <!-- svelte-ignore a11y-autofocus -->
      <input
        class="input"
        type="text"
        name="username"
        id="username"
        bind:value={username}
        required
        autofocus
      />
      <span class="icon is-small is-left">
        <i class="fas fa-user"></i>
      </span>
    </div>
  </div>
  <div class="field">
    <label class="label" for="password">{$i18n.t('auth.title--password')}</label>
    <div class="control has-icons-left">
      <input
        class="input"
        type="password"
        name="password"
        id="password"
        bind:value={password}
        required
      />
      <span class="icon is-small is-left">
        <i class="fas fa-lock"></i>
      </span>
    </div>
  </div>
  <div class="field">
    <div class="control">
      <button class="button is-primary" disabled={!submitEnabled} type="submit">
        {$i18n.t('navigation.login')}
      </button>
    </div>
  </div>

  <p>
    <SubstitutableText text={$i18n.t('auth.prose--register-now')}>
      <a slot="1" href={resolve('auth/registration/')} let:text>{text}</a>
    </SubstitutableText>
  </p>
</form>
