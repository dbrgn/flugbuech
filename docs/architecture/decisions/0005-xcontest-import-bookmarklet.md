# ADR 5: XContest Import with a Bookmarklet

- **Status:** Accepted
- **Date:** 2026-12-30

This is an architecture decision record (arc42, section 9). It records the
decisions and their reasons at the time; it is not updated with later changes
to the system.

## Context

Many pilots upload their flights to XContest first, and then enter the same
flight in Flugbuech: IGC file, comment, scored distance, track type and URL.
We want to prefill the form for adding a flight with this data.

XContest has no public, documented API for this. Its login form is protected
against bots with Cloudflare Turnstile, and its `robots.txt` disallows the
path of the IGC downloads for all bots. IGC downloads require a login.

In a manual test in a logged-in browser, a script on the flight page could
repeat the page's own API request and download the IGC file. With another (new)
account, XContest refused both requests, and also the download by hand.

## Decision

### A bookmarklet, started by the pilot

Pilots add a bookmark with JavaScript code to their browser. When they click
it on an XContest flight page, it reads the flight data and the IGC file with
their own XContest session, and opens the form for adding a flight. It only
handles the flight that is currently open. The pilot checks the form and
submits it as usual.

Bot protection is not circumvented: If XContest refuses a request, it is not
retried.

### Data is passed between the two tabs

The bookmarklet opens Flugbuech in a new tab, and passes the data with
`postMessage`. Flugbuech only accepts messages from
`https://www.xcontest.org`, sent by the tab that opened it. The bookmarklet
only sends data to the Flugbuech instance on which it was created. The backend
is not involved.

### The bookmarklet only transports data

The bookmarklet passes on the unmodified API response and IGC file. Flugbuech
validates and interprets them. Browsers don't update bookmarks, so as little
logic as possible should be in there.

If the bookmarklet itself has to change, pilots must delete the bookmark and
create it again. The installation page and the error messages say so.

### Readable source code

The bookmarklet is a regular, self-contained TypeScript function. The regular
production build minifies it, and the installation page converts it to a
`javascript:` URL at runtime.

## Consequences

- Flugbuech stores no XContest credentials, and the import works for every
  pilot who can download the IGC file on XContest.
- The import starts on XContest, not by entering a URL in Flugbuech.
- The import relies on undocumented behavior of XContest and may break at any
  time. Missing data must not prevent adding the flight by hand.
- The XContest tab has to stay open until the form is filled in.
- A `Cross-Origin-Opener-Policy` header on Flugbuech or XContest would break
  the connection between the tabs.
- Bookmarklets are cumbersome on mobile devices, so the import is aimed at
  desktop browsers.

## Alternatives Considered

- **Fetching in the backend, with XContest credentials:** allows entering a
  URL, but the bot protection prevents an automated login. Rejected.
- **Fetching in the backend, with a copied session cookie:** has to be renewed
  by hand, and all users would share one XContest session. Rejected.
- **Fetching in the Flugbuech frontend:** XContest doesn't allow cross-origin
  requests. Rejected.
- **A bookmarklet that loads its code from Flugbuech:** never has to be created
  again, but whatever Flugbuech serves would run in the pilot's XContest
  session, and a content security policy on XContest could block it. Rejected.
- **A browser extension:** more robust, but has to be published and maintained
  for several browsers. Rejected.
