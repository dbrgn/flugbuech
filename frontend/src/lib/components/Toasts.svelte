<!-- Toasts at the bottom of the viewport. Include once in the layout. -->
<script lang="ts">
  import {fly} from 'svelte/transition';

  import {i18n} from '#lib/i18n.ts';
  import {dismissToast, toasts} from '#lib/stores.ts';
</script>

<!-- Note: The live region must exist before toasts are added, so that they are announced -->
<div class="toasts" role="status" aria-live="polite">
  {#each $toasts as toast (toast.id)}
    <div
      class="notification"
      class:is-info={toast.severity === 'info'}
      class:is-success={toast.severity === 'success'}
      class:is-warning={toast.severity === 'warning'}
      class:is-danger={toast.severity === 'error'}
      transition:fly={{y: 20, duration: 200}}
    >
      <button
        type="button"
        class="delete"
        aria-label={$i18n.t('common.action--close')}
        on:click={() => dismissToast(toast.id)}
      ></button>
      {#if toast.icon}<i class="fa-solid {toast.icon}"></i>&nbsp;{/if}
      {toast.message}
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    bottom: 1rem;
    left: 50%;
    transform: translateX(-50%);
    width: min(32rem, calc(100vw - 2rem));
    z-index: 10000;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    pointer-events: none;
  }

  .toasts .notification {
    margin: 0;
    pointer-events: auto;
    box-shadow: 0 0.25rem 1rem rgba(0, 0, 0, 0.2);
  }
</style>
