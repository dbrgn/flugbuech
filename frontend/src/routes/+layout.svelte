<script lang="ts">
  import {onMount} from 'svelte';

  import LanguageSwitcher from '#lib/components/LanguageSwitcher.svelte';
  import NavbarItem from '#lib/components/NavbarItem.svelte';
  import ThemeSwitcher from '#lib/components/ThemeSwitcher.svelte';
  import Toasts from '#lib/components/Toasts.svelte';
  import {i18n, initializeI18n} from '#lib/i18n.ts';
  import {loginState, refreshLoginState} from '#lib/stores.ts';
  import {initializeTheme} from '#lib/theme.ts';
  import {APP_COMMIT, APP_VERSION} from '#lib/version.ts';

  import {beforeNavigate} from '$app/navigation';
  import {resolve} from '$app/paths';
  import {updated} from '$app/state';

  let menuOpened = false;

  // If a new deployment was detected, turn the next navigation into a full page load, so that
  // the user gets the new frontend code. Programmatic navigations (`goto`) are excluded, because
  // they usually follow a form submission and a reload would discard the pending flash messages.
  //
  // The full page load is deferred until all `beforeNavigate` callbacks have run, and skipped if
  // one of them cancelled the navigation (e.g. the unsaved changes guard of a form).
  beforeNavigate(({willUnload, to, type, complete}) => {
    if (!updated.current || willUnload || !to?.url || type === 'goto') {
      return;
    }
    const href = to.url.href;
    let cancelled = false;
    complete.catch(() => {
      cancelled = true;
    });
    setTimeout(() => {
      if (!cancelled) {
        location.href = href;
      }
    });
  });

  function toggleMenu(): void {
    menuOpened = !menuOpened;
  }

  function closeMenu(): void {
    menuOpened = false;
  }

  // Note: Refresh the login state before the pages are mounted (`onMount` of a page runs before
  // the `onMount` of the layout), since some pages check it on mount. Otherwise, they consider
  // the user logged out and redirect to the login page, which then redirects back.
  refreshLoginState();

  onMount(() => {
    initializeI18n();
    initializeTheme();
  });
</script>

<!-- Navbar -->
<nav class="navbar" aria-label="main navigation">
  <div class="navbar-brand">
    <div class="navbar-item">
      <span class="icon is-small fa-solid fa-parachute-box"></span>
    </div>

    <a
      role="button"
      id="burger-menu-button"
      class="navbar-burger burger"
      aria-label="menu"
      aria-expanded="false"
      data-target="navbar-contents"
      tabindex="0"
      class:is-active={menuOpened}
      on:click={toggleMenu}
      on:keydown={(event) => {
        if (['Enter', ' '].includes(event.key)) {
          event.stopPropagation();
          event.preventDefault();
          toggleMenu();
        }
      }}
    >
      <span aria-hidden="true"></span>
      <span aria-hidden="true"></span>
      <span aria-hidden="true"></span>
    </a>
  </div>
  <div id="navbar-contents" class="navbar-menu" class:is-active={menuOpened}>
    <div class="navbar-start">
      <NavbarItem text={$i18n.t('navigation.home', 'Home')} href={resolve('/')} {closeMenu} />
      {#if $loginState?.username}
        <NavbarItem
          text={$i18n.t('navigation.gliders', 'My Gliders')}
          href={resolve('gliders/')}
          {closeMenu}
        />
        <NavbarItem
          text={$i18n.t('navigation.locations', 'My Locations')}
          href={resolve('locations/')}
          {closeMenu}
        />
        <NavbarItem
          text={$i18n.t('navigation.flights', 'My Flights')}
          href={resolve('flights/')}
          {closeMenu}
        />
        <NavbarItem
          text={$i18n.t('navigation.stats', 'Stats')}
          href={resolve('stats/')}
          {closeMenu}
        />
        <NavbarItem
          text={$i18n.t('navigation.submit', 'Submit flight')}
          href={resolve('flights/add/')}
          {closeMenu}
        />
      {:else}
        <NavbarItem
          text={$i18n.t('navigation.screenshots', 'Screenshots')}
          href={resolve('screenshots/')}
          {closeMenu}
        />
      {/if}
    </div>
    <div class="navbar-end">
      <ThemeSwitcher />
      <LanguageSwitcher />
      <div class="navbar-item">
        <div class="buttons">
          {#if $loginState?.username}
            <NavbarItem
              text={$i18n.t('navigation.profile', 'Profile')}
              href={resolve('profile/')}
              type="button"
              {closeMenu}
            />
            <NavbarItem
              text={$i18n.t('navigation.logout', 'Logout')}
              href={resolve('auth/logout/')}
              type="button"
              reload={true}
              {closeMenu}
            />
          {:else}
            <NavbarItem
              text={$i18n.t('navigation.login', 'Login')}
              href={resolve('auth/login/')}
              type="button"
              {closeMenu}
            />
            <NavbarItem
              text={$i18n.t('navigation.register', 'Register')}
              href={resolve('auth/registration/')}
              type="button"
              {closeMenu}
            />
          {/if}
        </div>
      </div>
    </div>
  </div>
</nav>

<!-- Header -->
<section class="hero is-medium main-header">
  <header class="hero-body">
    <div class="container">
      <h1 class="title">Flugbuech</h1>
      <p class="subtitle">
        {$i18n.t('layout.welcome', 'Welcome, {name}!', {
          name: $loginState?.username || $i18n.t('layout.visitor', 'Visitor'),
        })}
      </p>
    </div>
  </header>
</section>

<!-- New version notice -->
{#if updated.current}
  <div class="section update-notice">
    <div class="container">
      <div class="notification is-info is-light">
        <span>
          <i class="fa-solid fa-circle-info"></i>&nbsp;
          {$i18n.t('layout.update-available', 'A new version of Flugbuech is available.')}
        </span>
        <button class="button is-small is-info" on:click={() => location.reload()}>
          {$i18n.t('layout.update-reload', 'Reload')}
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Content -->
<div class="section">
  <div class="container">
    <slot />
  </div>
</div>

<Toasts />

<!-- Footer -->
<footer class="section">
  <div class="container">
    &copy; 2019&ndash;2026 Danilo Bargen | <a href="https://github.com/dbrgn/flugbuech">
      {$i18n.t('layout.sourcecode', 'Source Code')}
    </a>
    |
    <a href="https://github.com/dbrgn/flugbuech/issues">
      {$i18n.t('layout.issue-tracker', 'Issue Tracker')}
    </a>
    |
    <a href={resolve('privacy-policy/')}>
      {$i18n.t('layout.privacy-policy', 'Privacy Policy')}
    </a>
    |
    <a href="mailto:flugbuech@bargen.dev">
      {$i18n.t('layout.contact', 'Contact')}
    </a>
    |
    {#if APP_COMMIT === undefined}
      <a href="https://github.com/dbrgn/flugbuech/releases/tag/v{APP_VERSION}">v{APP_VERSION}</a>
    {:else}
      <a href="https://github.com/dbrgn/flugbuech/commit/{APP_COMMIT}">
        v{APP_VERSION}+{APP_COMMIT}
      </a>
    {/if}
  </div>
</footer>

<style>
  .main-header {
    background: linear-gradient(rgba(0, 0, 0, 0.3), rgba(0, 0, 0, 0.5)), url('/img/bg.jpg');
    background-repeat: no-repeat;
    background-position: center center;
    background-size: cover;
  }

  .main-header h1 {
    font-size: 4em;
    color: #eee;
  }

  .main-header .subtitle {
    color: #eee;
  }

  /* Reuse the section's horizontal padding, so the notice aligns with the content */
  .update-notice {
    padding-top: 1.5rem;
    padding-bottom: 0;
  }

  .update-notice .notification {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  /** Bulma CSS variable customization */

  :root {
    /* Use dark native form controls and scrollbars when the system prefers a dark theme */
    color-scheme: light dark;

    /* Link color: A more soft, slightly desaturated blue */
    --bulma-link-h: 204.1deg;
    --bulma-link-s: 80%;

    /* Primary color: Blue instead of teal */
    --bulma-primary-h: 204.1deg;
    --bulma-primary-s: 85.8%;
    --bulma-primary-l: 50.4%;
  }

  :global(:root[data-theme='light']) {
    color-scheme: light;
  }

  :global(:root[data-theme='dark']) {
    color-scheme: dark;
  }

  /* Link color, light theme only: Darker links on the light background. The dark theme uses the
     Bulma defaults, since these values would make links barely readable on a dark background. */
  :global(:root[data-theme='light']) {
    --bulma-link-on-scheme-l: 45%;
    --bulma-active-color-l-delta: -25%;
  }

  @media (prefers-color-scheme: light) {
    :global(:root:not([data-theme='dark'])) {
      --bulma-link-on-scheme-l: 45%;
      --bulma-active-color-l-delta: -25%;
    }
  }

  /* Modal dialogs, dark theme only: Lift the dialog off the dimmed page with a lighter surface
     and a thin border. Otherwise, it's barely distinguishable from the modal background. */
  :global(:root[data-theme='dark']) {
    --dialog-background: var(--bulma-background);
    --dialog-border-color: var(--bulma-border);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme='light'])) {
      --dialog-background: var(--bulma-background);
      --dialog-border-color: var(--bulma-border);
    }
  }

  :global(.button) {
    /* Button: Slightly less padding */
    --bulma-button-padding-vertical: 0.4em;
    --bulma-button-padding-horizontal: 0.75em;
  }

  :global(.button.is-primary),
  :global(.button.is-danger) {
    /* Button: White text instead of black */
    --bulma-button-color-l: 100%;
  }

  :global(.message.is-primary),
  :global(.message.is-danger) {
    /* Message header: White text instead of black */
    --bulma-message-header-color-l: 100%;
  }

  :global(.modal .message-body) {
    /* Modal dialogs: Neutral body below the colored header, instead of a body tinted in the
       message color (which is a dark red in the dark theme) */
    background-color: var(--dialog-background, var(--bulma-scheme-main));
    color: var(--bulma-text);
  }

  :global(.modal .message) {
    box-shadow: 0 0 0 1px var(--dialog-border-color, transparent);
  }

  :global(.modal-background) {
    /* Slightly less dark modal background */
    --bulma-modal-background-background-color: hsla(
      var(--bulma-scheme-h),
      var(--bulma-scheme-s),
      var(--bulma-scheme-invert-l),
      0.78
    );
  }
</style>
