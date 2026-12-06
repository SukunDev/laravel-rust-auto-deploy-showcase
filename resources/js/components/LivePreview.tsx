import { useState } from 'react';

import { hostOf } from '../lib/time';
import BrowserFrame from './BrowserFrame';

const widths = { desktop: 'w-full', tablet: 'w-[768px]', mobile: 'w-[390px]' } as const;

type Device = keyof typeof widths;

/** The screenshot by default, switching to the running site itself in an iframe on request. */
export default function LivePreview({ url, screenshot }: { url: string; screenshot: string | null }) {
    const [live, setLive] = useState(false);
    const [device, setDevice] = useState<Device>('desktop');

    return (
        <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex rounded-md border border-line bg-white p-0.5 text-sm" role="tablist">
                    <button
                        type="button"
                        role="tab"
                        aria-selected={!live}
                        onClick={() => setLive(false)}
                        className={`rounded px-3 py-1 ${!live ? 'bg-ink text-white' : 'text-ink-soft'}`}
                    >
                        Screenshot
                    </button>
                    <button
                        type="button"
                        role="tab"
                        aria-selected={live}
                        onClick={() => setLive(true)}
                        className={`rounded px-3 py-1 ${live ? 'bg-ink text-white' : 'text-ink-soft'}`}
                    >
                        Live
                    </button>
                </div>
                {live && (
                    <div className="flex gap-1 text-sm">
                        {(Object.keys(widths) as Device[]).map((option) => (
                            <button
                                key={option}
                                type="button"
                                onClick={() => setDevice(option)}
                                aria-pressed={device === option}
                                className={`rounded px-2.5 py-1 capitalize ${device === option ? 'bg-kunyit-soft text-ink' : 'text-ink-soft hover:text-ink'}`}
                            >
                                {option}
                            </button>
                        ))}
                    </div>
                )}
            </div>
            {live ? (
                <div className="flex justify-center overflow-x-auto rounded-lg border border-line bg-paper p-3">
                    <iframe
                        title={`Preview ${hostOf(url)}`}
                        src={url}
                        className={`h-[640px] max-w-full rounded-md bg-white ${widths[device]}`}
                    />
                </div>
            ) : (
                <BrowserFrame url={url} screenshot={screenshot} />
            )}
        </div>
    );
}
