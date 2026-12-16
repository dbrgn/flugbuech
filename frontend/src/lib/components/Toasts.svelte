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
      {#if toast.icon}
        <span class="icon"><i class="fa-solid {toast.icon}"></i></span>
      {/if}
      <span class="toast-message">{toast.message}</span>
      <button
        type="button"
        class="delete"
        aria-label={$i18n.t('common.action--close')}
        on:click={() => dismissToast(toast.id)}
      ></button>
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

  /* Icon, message and close button side by side, so that the message never overlaps the close
     button and wrapped lines stay aligned */
  .toasts .notification {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
    margin: 0;
    padding: 1rem 1rem 1rem 1.25rem;
    pointer-events: auto;
    box-shadow: 0 0.25rem 1rem rgba(0, 0, 0, 0.2);
  }

  .toasts .toast-message {
    flex: 1;
    line-height: 1.5rem;
  }

  /* Bulma positions the close button absolutely in the corner. Note: It must stay positioned
     (relative), since it draws the cross with absolutely positioned pseudo-elements. */
  .toasts .notification > .delete {
    position: relative;
    inset: auto;
    flex-shrink: 0;
    margin-top: 0.125rem;
  }
</style>
