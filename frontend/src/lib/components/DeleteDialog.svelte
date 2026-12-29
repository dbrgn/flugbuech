<!--
  @component
  Asks for confirmation, deletes an item through the API and shows an error if that fails. Render it
  as long as an item is selected for deletion, and clear the selection in `onClose`.
-->
<script lang="ts">
  import {apiDelete, extractResponseError} from '#lib/api.ts';
  import {unreachable} from '#lib/assert.ts';
  import DialogModal from '#lib/components/DialogModal.svelte';
  import MessageModal from '#lib/components/MessageModal.svelte';
  import {i18n} from '#lib/i18n.ts';
  import {addFlash} from '#lib/stores.ts';

  import {refreshAll} from '$app/navigation';
  import {resolve} from '$app/paths';

  interface Props {
    /** API URL of the item, which the DELETE request is sent to */
    url: string;
    /** Title of the confirmation dialog, e.g. "Delete glider" */
    title: string;
    /** The question to confirm */
    message: string;
    /** Flash message to add once the item is deleted */
    successMessage: string;
    /** Get the text of the error dialog, based on the reason for the failure */
    errorMessage: (reason: string) => string;
    /** Called once the item is deleted, before the page data is reloaded */
    onDeleted: () => void;
    /** Called when the dialog should be closed, whether the item was deleted or not */
    onClose: () => void;
  }

  const {url, title, message, successMessage, errorMessage, onDeleted, onClose}: Props = $props();

  type DialogState =
    | {type: 'confirm'}
    | {type: 'deleting'}
    | {type: 'authentication-error'}
    | {type: 'api-error'; reason: string};

  let dialog = $state<DialogState>({type: 'confirm'});

  async function deleteItem(): Promise<void> {
    dialog = {type: 'deleting'};
    console.info(`Deleting ${url}`);

    let response: Response;
    try {
      response = await apiDelete(url);
    } catch (error) {
      dialog = {type: 'api-error', reason: error instanceof Error ? error.message : String(error)};
      // No response, e.g. offline or server unreachable. Don't reload the data: if that failed too,
      // the error page would replace this dialog and prevent a retry.
      return;
    }

    switch (response.status) {
      case 204:
        addFlash({message: successMessage, severity: 'success', icon: 'fa-trash-can'});
        onClose();
        onDeleted();
        break;
      case 401:
        dialog = {type: 'authentication-error'};
        break;
      default:
        dialog = {type: 'api-error', reason: await extractResponseError(response)};
        break;
    }
    await refreshAll();
  }
</script>

{#if dialog.type === 'confirm' || dialog.type === 'deleting'}
  <DialogModal {title} {message} dialogClass="is-danger">
    <section slot="buttons">
      <button class="button" disabled={dialog.type === 'deleting'} onclick={onClose}>
        {$i18n.t('common.action--no-cancel')}
      </button>
      <button
        class="button is-danger"
        disabled={dialog.type === 'deleting'}
        onclick={() => void deleteItem()}
      >
        {$i18n.t('common.action--yes-delete')}
      </button>
    </section>
  </DialogModal>
{:else if dialog.type === 'authentication-error'}
  <MessageModal
    type="warning"
    title={$i18n.t('common.error--authentication-error')}
    message={$i18n.t('common.error--login-session-expired')}
    showClose={false}
  >
    <section slot="buttons">
      <a href={resolve('auth/login/')} class="button is-warning">{$i18n.t('navigation.login')}</a>
    </section>
  </MessageModal>
{:else if dialog.type === 'api-error'}
  <MessageModal
    type="error"
    title={$i18n.t('common.error--api-error')}
    message={errorMessage(dialog.reason)}
    showClose={true}
    on:closed={onClose}
  />
{:else}
  {unreachable(dialog)}
{/if}
