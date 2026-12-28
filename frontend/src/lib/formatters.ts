import type {f64, u53} from '#lib/number-types.ts';

/**
 * Format a duration (in seconds) as "hh:mm".
 *
 * Example: formatDuration(3780) === "01:03"
 */
export function formatDuration(seconds: u53): string {
    const hours = Math.floor(seconds / 3600)
        .toString()
        .padStart(2, '0');
    const minutes = (Math.floor(seconds / 60) % 60).toString().padStart(2, '0');
    return `${hours}:${minutes}`;
}

/**
 * Format a date as "YYYY-mm-dd".
 */
export function formatDate(date: Date): string {
    return date.toISOString().slice(0, 10);
}

/**
 * Format a time as "hh:mm".
 */
export function formatTime(time: Date): string {
    return time.toISOString().slice(11, 16);
}

/**
 * Format a datetime as "YYYY-mm-dd hh:mm".
 */
export function formatDateTime(datetime: Date): string {
    return `${formatDate(datetime)} ${formatTime(datetime)}`;
}

/**
 * Format a distance in km.
 *
 * Example: formatDistance(13.37123) === "13.37 km"
 */
export function formatDistance(km: f64): string {
    return `${km.toFixed(2).replace(/\.?0*$/g, '')} km`;
}

/**
 * Format a part of a total as a rounded percentage. Returns "<1%" for a non-zero part that would
 * otherwise be rounded down to "0%".
 *
 * Example: formatPercentage(1, 3) === "33%"
 */
export function formatPercentage(part: u53, total: u53): string {
    const percentage = Math.round((part / total) * 100);
    if (percentage === 0 && part > 0) {
        return '<1%';
    }
    return `${percentage}%`;
}

/**
 * Format a file size in bytes with binary units (1 KiB = 1024 B) and one decimal.
 *
 * Example: formatFileSize(1536) === "1.5 KiB"
 */
export function formatFileSize(bytes: u53): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KiB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}
