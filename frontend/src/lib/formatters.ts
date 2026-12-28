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
 * Format a time of day (hours, minutes and seconds) as "hh:mm", rounded to the nearest minute.
 *
 * Not suitable for durations: The result is at most "23:59", since rounding up the last half
 * minute of the day would result in "24:00", which isn't a valid time.
 *
 * Example: formatTimeOfDay([14, 5, 30]) === "14:06"
 */
export function formatTimeOfDay([hours, minutes, seconds]: [
    hours: u53,
    minutes: u53,
    seconds: u53,
]): string {
    const minutesOfDay = hours * 60 + minutes + (seconds >= 30 ? 1 : 0);
    return formatDuration(Math.min(minutesOfDay, 24 * 60 - 1) * 60);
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

/**
 * Format a cost in whole units of its currency, or as a plain number if the currency is unknown.
 *
 * The format follows the browser locales, not the app language, since it depends on the country.
 *
 * Example: formatCost(4200, 'CHF', 'en') === "CHF 4,200" (with a non-breaking space)
 */
export function formatCost(
    cost: u53,
    currency: string | undefined,
    locales: string | readonly string[] = navigator.languages,
): string {
    return new Intl.NumberFormat(locales, {
        maximumFractionDigits: 0,
        ...(currency === undefined ? {} : {style: 'currency', currency}),
    }).format(cost);
}
