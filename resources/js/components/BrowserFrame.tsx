import { hostOf } from '../lib/time';

interface Props {
    url: string;
    screenshot: string | null;
    className?: string;
}

/** A deployment's screenshot, framed as the browser window a visitor would see it in. */
export default function BrowserFrame({ url, screenshot, className = '' }: Props) {
    return (
        <div className={`overflow-hidden rounded-lg border border-line bg-white ${className}`}>
            <div className="flex items-center gap-2 border-b border-line bg-paper px-3 py-2">
                <span className="flex gap-1">
                    <span className="size-2 rounded-full bg-line" />
                    <span className="size-2 rounded-full bg-line" />
                    <span className="size-2 rounded-full bg-line" />
                </span>
                <span className="truncate font-mono text-[11px] text-ink-soft">{hostOf(url)}</span>
            </div>
            <div className="aspect-[16/10] bg-paper">
                {screenshot ? (
                    <img
                        src={screenshot}
                        alt={`Screenshot of ${hostOf(url)}`}
                        className="size-full object-cover object-top"
                        loading="lazy"
                    />
                ) : (
                    <div className="flex size-full items-center justify-center text-sm text-ink-soft/70">
                        Screenshot appears after a successful deploy
                    </div>
                )}
            </div>
        </div>
    );
}
