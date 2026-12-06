const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 31_536_000],
    ['month', 2_592_000],
    ['day', 86_400],
    ['hour', 3_600],
    ['minute', 60],
];

const relative = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });

export function timeAgo(value: string): string {
    const seconds = (new Date(value).getTime() - Date.now()) / 1000;

    for (const [unit, size] of units) {
        if (Math.abs(seconds) >= size) {
            return relative.format(Math.round(seconds / size), unit);
        }
    }

    return 'just now';
}

export function duration(start: string | null, end: string | null): string | null {
    if (!start) {
        return null;
    }

    const seconds = Math.max(
        0,
        Math.round(((end ? new Date(end) : new Date()).getTime() - new Date(start).getTime()) / 1000),
    );

    return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

export function hostOf(url: string): string {
    return url.replace(/^https?:\/\//, '');
}
