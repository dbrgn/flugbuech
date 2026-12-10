// See https://kit.svelte.dev/docs/types#app
// for information about these interfaces
declare global {
    /** App version, injected at build time from package.json (see vite.config.ts) */
    const __APP_VERSION__: string;
    /** Short git commit hash for non-release builds, empty for releases (see vite.config.ts) */
    const __APP_COMMIT__: string;

    namespace App {
        // interface Error {}
        // interface Locals {}
        // interface PageData {}
        // interface PageState {}
        // interface Platform {}
    }
}

export {};
