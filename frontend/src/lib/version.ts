/**
 * The app version (shared by backend and frontend), injected at build time.
 */
export const APP_VERSION: string = __APP_VERSION__;

/**
 * Short git commit hash for builds that are not releases (e.g. from the main branch), injected at
 * build time. Undefined for release builds.
 */
export const APP_COMMIT: string | undefined = __APP_COMMIT__ === '' ? undefined : __APP_COMMIT__;
