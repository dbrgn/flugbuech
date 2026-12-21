<script lang="ts">
  import {formatFileSize} from '#lib/formatters.ts';
  import {i18n} from '#lib/i18n.ts';

  import type {GliderEventDocument} from './api';
  import {
    checkDocumentFiles,
    DOCUMENT_ACCEPT,
    MAX_DOCUMENT_BYTES,
    MAX_DOCUMENTS_PER_EVENT,
    type DocumentRejectionReason,
  } from './glider-events';

  /** Documents already saved on the event */
  export let existing: GliderEventDocument[];
  /** IDs of existing documents that should be deleted on save */
  export let removedIds: number[];
  /** Files that should be uploaded on save */
  export let pending: File[];
  /** Error messages of pending files that failed to upload */
  export let failed: Map<File, string>;

  const maxSize = `${MAX_DOCUMENT_BYTES / 1024 / 1024} MB`;

  let rejected: {file: File; reason: DocumentRejectionReason}[] = [];

  $: kept = existing.filter((document) => !removedIds.includes(document.id));

  function rejectionMessage(reason: DocumentRejectionReason): string {
    switch (reason) {
      case 'too-large':
        return $i18n.t('gliderEvent.warning--document-too-large', {maxSize});
      case 'wrong-type':
        return $i18n.t('gliderEvent.warning--document-wrong-type');
      case 'too-many':
        return $i18n.t('gliderEvent.warning--document-too-many', {
          maxCount: MAX_DOCUMENTS_PER_EVENT,
        });
      case 'empty':
        return $i18n.t('gliderEvent.warning--document-empty');
    }
  }

  function isPdf(contentType: string, filename: string): boolean {
    return contentType === 'application/pdf' || filename.toLowerCase().endsWith('.pdf');
  }

  function pickFiles(input: HTMLInputElement): void {
    const result = checkDocumentFiles([...(input.files ?? [])], kept.length + pending.length);
    pending = [...pending, ...result.accepted];
    rejected = result.rejected;
    // Allow picking the same file again, e.g. after removing it
    input.value = '';
  }
</script>

<div class="field documents-field">
  {#if kept.length > 0 || pending.length > 0 || rejected.length > 0}
    <ul class="documents">
      {#each kept as document (document.id)}
        <li>
          <span class="icon">
            <i
              class="fa-solid {isPdf(document.contentType, document.filename)
                ? 'fa-file-pdf'
                : 'fa-file-image'}"
            ></i>
          </span>
          <span class="filename">{document.filename}</span>
          <span class="size">{formatFileSize(document.sizeBytes)}</span>
          <button
            class="button is-small"
            type="button"
            on:click={() => (removedIds = [...removedIds, document.id])}
          >
            {$i18n.t('gliderEvent.action--remove-document')}
          </button>
        </li>
      {/each}
      {#each pending as file (file)}
        <li>
          <span class="icon">
            <i class="fa-solid {isPdf(file.type, file.name) ? 'fa-file-pdf' : 'fa-file-image'}"></i>
          </span>
          <span class="filename">{file.name}</span>
          <span class="size">{formatFileSize(file.size)}</span>
          <button
            class="button is-small"
            type="button"
            on:click={() => (pending = pending.filter((candidate) => candidate !== file))}
          >
            {$i18n.t('gliderEvent.action--remove-document')}
          </button>
          {#if failed.has(file)}
            <div class="document-error">
              {$i18n.t('common.error', {message: failed.get(file)})}
            </div>
          {/if}
        </li>
      {/each}
      {#each rejected as rejection (rejection.file)}
        <li>
          <span class="icon"><i class="fa-solid fa-triangle-exclamation"></i></span>
          <span class="filename">{rejection.file.name}</span>
          <div class="document-error">
            {$i18n.t('common.error', {message: rejectionMessage(rejection.reason)})}
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="file">
    <label class="file-label">
      <input
        id="documents"
        class="file-input"
        type="file"
        multiple
        accept={DOCUMENT_ACCEPT}
        on:change={(changeEvent) => pickFiles(changeEvent.currentTarget)}
      />
      <span class="file-cta">
        <span class="file-icon"><i class="fa-solid fa-upload"></i></span>
        <span class="file-label">{$i18n.t('gliderEvent.action--add-documents')}</span>
      </span>
    </label>
  </div>
  <p class="formhint">
    {$i18n.t('gliderEvent.hint--documents', {maxSize, maxCount: MAX_DOCUMENTS_PER_EVENT})}
  </p>
</div>

<style>
  .documents {
    margin-bottom: 0.75em;
  }

  .documents li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5em;
    margin-bottom: 0.4em;
  }

  .documents .filename {
    overflow-wrap: anywhere;
  }

  .documents .size {
    color: #7a7a7a;
    white-space: nowrap;
  }

  .document-error {
    flex-basis: 100%;
    color: #ff3860;
    font-size: 0.8em;
  }

  .formhint {
    margin-top: 0.4em;
    margin-bottom: 0.4em;
  }
</style>
