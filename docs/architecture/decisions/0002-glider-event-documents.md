# ADR 2: Documents on Glider Events

- **Status:** Accepted, implemented in
  [#319](https://github.com/dbrgn/flugbuech/pull/319)
- **Date:** 2026-12-21

This is an architecture decision record (arc42, section 9). It records the
decisions and their reasons at the time; it is not updated with later changes
to the system.

## Context

Glider events (ADR 1) record inspections, repairs and incidents. Pilots also
have the paperwork for them, such as an inspection report, a workshop invoice
or photos of a repair, and want to keep it with the event, e.g. for resale,
warranty or the next inspection. The documents are for safekeeping: they are
downloaded when needed, not viewed inside Flugbuech.

IGC files are already stored as `bytea` in Postgres, uploaded as base64
inside the flight JSON and downloaded through a cookie-authenticated
responder. No files live on disk. The bundled nginx allows request bodies of
8 MiB (`client_max_body_size 8M`, where `M` is 1024²), and Rocket's JSON limit
is 10 MiB.

Documents may contain personal data such as names, addresses or invoice
details.

## Decision

### Storage in Postgres

A new table `glider_event_documents` stores the metadata and the bytes
(`bytea`). The existing foreign keys cascade deletes from user to glider to
event to document. Listing queries never select the bytes; a separate model
with the data is used only for downloads.

### One raw upload per document

- Events are saved as before. Each document is then sent as a separate request
  with the raw file as body to a dedicated endpoint.
- A failed upload doesn't lose the event: the form stays open, switches to
  editing the saved event and retries only the remaining files.
- Creating an event returns its ID, so the frontend can upload to it.

### Type detection by magic bytes

- Allowed types are PDF, PNG and JPEG. The type is detected from the first
  bytes of the content only. The file name extension and the request
  `Content-Type` are ignored.
- File names are sanitized with an allowlist: path components are removed,
  and only letters, marks, numbers, punctuation, symbols and spaces are kept
  (by Unicode general category). The name always ends with an extension of
  the detected type, and is shortened to 255 characters.

### Downloads are always attachments

Downloads use `Content-Disposition: attachment` and
`X-Content-Type-Options: nosniff`. Browsers never render an uploaded file on
Flugbuech's origin, which rules out stored XSS through a crafted file.

### Limits

- At most 8 MiB per document and 5 documents per event. The limit is
  enforced in the application, in a transaction that locks the event row, so
  concurrent uploads can't exceed it.
- The bundled `nginx.conf` stays unchanged: with raw bodies, an 8 MiB document
  is exactly 8 MiB of request body, which `8M` allows. Custom deployments must
  allow at least 8 MiB.

## Consequences

- Documents are part of normal database backups, and nothing can be orphaned
  on disk. The database grows by up to 40 MiB per event.
- Uploads are not atomic with saving the event, so the form has to handle
  partial failures.
- Custom deployments with a smaller request body limit (nginx defaults to
  1 MiB) reject uploads until they raise it. The changelog says so.
- The privacy policy mentions the documents, since they may contain personal
  data.
- No previews, renaming, replacing or other file types for now. Per-user
  quotas and virus scanning are not provided.

## Alternatives Considered

- **Files on a Docker volume, metadata in the database:** keeps the database
  smaller, but backups would cover two places, cascading deletes would also
  have to remove files (or orphans accumulate), and every deployment would
  need a new volume. Rejected, since storing in Postgres matches IGC files and
  keeps everything in one place.
- **Base64 documents inside the event JSON:** atomic, but requests would reach
  about 54 MB, so nginx and Rocket's JSON limit would both have to be raised
  that high, and a failure would retry everything. Rejected.
- **Trusting the file extension or `Content-Type`:** both are controlled by
  the client. Rejected.
