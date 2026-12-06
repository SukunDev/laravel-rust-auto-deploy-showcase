import { ArrowUpRight, Eye, Monitor, Smartphone, Tablet, X } from 'lucide-react';
import { useEffect, useState } from 'react';

interface Showcase {
    name: string;
    slug: string;
    description: string | null;
    framework: string | null;
    url: string;
    screenshot_url: string | null;
}

interface Props {
    showcases: Showcase[];
}

const devices = {
    desktop: { width: 'w-full', label: 'Desktop', icon: Monitor },
    tablet: { width: 'w-[768px]', label: 'Tablet', icon: Tablet },
    mobile: { width: 'w-[390px]', label: 'Mobile', icon: Smartphone },
} as const;

type Device = keyof typeof devices;

export default function Home({ showcases }: Props) {
    const [active, setActive] = useState<Showcase | null>(null);
    const [device, setDevice] = useState<Device>('desktop');

    useEffect(() => {
        if (!active) {
            return;
        }
        const close = (event: KeyboardEvent) => event.key === 'Escape' && setActive(null);
        window.addEventListener('keydown', close);
        document.body.style.overflow = 'hidden';

        return () => {
            window.removeEventListener('keydown', close);
            document.body.style.overflow = '';
        };
    }, [active]);

    return (
        <div className="min-h-screen bg-paper font-ui text-ink antialiased">
            <header className="border-b border-line/70">
                <div className="mx-auto flex max-w-6xl items-center justify-between gap-6 px-6 py-4">
                    <a href="/" className="flex items-center gap-2 text-lg font-bold tracking-tight">
                        <span className="grid size-8 place-items-center rounded-md bg-kunyit text-sm font-bold">A</span>
                        Autodeploy
                    </a>
                    <a href="/admin/projects" className="text-sm font-medium text-ink-soft hover:text-ink">
                        Dashboard
                    </a>
                </div>
            </header>

            <section className="mx-auto max-w-6xl px-6 pt-16 pb-10">
                <p className="text-xs font-semibold tracking-[0.2em] text-nila uppercase">Showcase</p>
                <h1 className="mt-2 text-4xl font-bold tracking-tight text-balance md:text-6xl">
                    Pushed to Git, <span className="font-serif font-normal italic">running live.</span>
                </h1>
                <p className="mt-4 max-w-xl text-lg text-ink-soft">
                    Every site below was built and deployed automatically from its repository, each on its own
                    subdomain. Open one to try it on desktop, tablet, or mobile.
                </p>
            </section>

            <main className="mx-auto max-w-6xl px-6 pb-20">
                {showcases.length === 0 ? (
                    <p className="rounded-xl border border-dashed border-line py-16 text-center text-ink-soft">
                        No showcases are live yet.
                    </p>
                ) : (
                    <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
                        {showcases.map((showcase) => (
                            <article
                                key={showcase.slug}
                                className="group flex flex-col overflow-hidden rounded-xl border border-line bg-white transition hover:-translate-y-0.5 hover:shadow-lg hover:shadow-ink/10"
                            >
                                <button
                                    onClick={() => setActive(showcase)}
                                    aria-label={`Preview ${showcase.name}`}
                                    className="relative aspect-[16/10] overflow-hidden bg-paper"
                                >
                                    {showcase.screenshot_url ? (
                                        <img
                                            src={showcase.screenshot_url}
                                            alt={`Homepage of ${showcase.name}`}
                                            loading="lazy"
                                            className="size-full object-cover object-top transition duration-500 group-hover:scale-[1.03]"
                                        />
                                    ) : (
                                        <iframe
                                            src={showcase.url}
                                            title={showcase.name}
                                            loading="lazy"
                                            tabIndex={-1}
                                            className="pointer-events-none absolute top-0 left-0 h-[400%] w-[400%] origin-top-left scale-25"
                                        />
                                    )}
                                </button>
                                <div className="flex flex-1 flex-col gap-4 p-5">
                                    <div>
                                        {showcase.framework && (
                                            <p className="text-xs font-semibold tracking-wide text-nila uppercase">
                                                {showcase.framework.replace('_', ' ')}
                                            </p>
                                        )}
                                        <h2 className="mt-1 text-lg font-semibold">{showcase.name}</h2>
                                        {showcase.description && (
                                            <p className="mt-1.5 text-sm leading-relaxed text-ink-soft">
                                                {showcase.description}
                                            </p>
                                        )}
                                    </div>
                                    <div className="mt-auto flex gap-2 text-sm">
                                        <button
                                            onClick={() => setActive(showcase)}
                                            className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-full border border-ink/15 px-4 py-2.5 font-semibold transition hover:border-ink/40"
                                        >
                                            <Eye className="size-4" /> Preview
                                        </button>
                                        <a
                                            href={showcase.url}
                                            target="_blank"
                                            rel="noopener"
                                            className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-full bg-ink px-4 py-2.5 font-semibold text-white transition hover:bg-nila"
                                        >
                                            Visit <ArrowUpRight className="size-4" />
                                        </a>
                                    </div>
                                </div>
                            </article>
                        ))}
                    </div>
                )}
            </main>

            <footer className="border-t border-line">
                <div className="mx-auto max-w-6xl px-6 py-8 text-sm text-ink-soft">
                    Built with Laravel Rust, Docker, and Caddy.
                </div>
            </footer>

            {active && (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-label={`Preview of ${active.name}`}
                    className="fixed inset-0 z-30 flex flex-col bg-ink/95 text-white backdrop-blur-sm"
                >
                    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-4 py-3 md:px-6">
                        <span className="font-semibold">{active.name}</span>
                        <div className="hidden gap-1 rounded-full bg-white/10 p-1 text-sm sm:flex">
                            {(Object.keys(devices) as Device[]).map((option) => {
                                const Icon = devices[option].icon;
                                return (
                                    <button
                                        key={option}
                                        onClick={() => setDevice(option)}
                                        aria-pressed={device === option}
                                        className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 transition ${device === option ? 'bg-white text-ink' : 'text-white/70 hover:text-white'}`}
                                    >
                                        <Icon className="size-4" />
                                        {devices[option].label}
                                    </button>
                                );
                            })}
                        </div>
                        <div className="flex items-center gap-2 text-sm">
                            <a
                                href={active.url}
                                target="_blank"
                                rel="noopener"
                                className="inline-flex items-center gap-1 rounded-full px-3 py-1.5 text-white/70 hover:text-white"
                            >
                                New tab <ArrowUpRight className="size-4" />
                            </a>
                            <button
                                onClick={() => setActive(null)}
                                aria-label="Close preview"
                                className="rounded-full p-1.5 text-white/70 hover:bg-white/10 hover:text-white"
                            >
                                <X className="size-5" />
                            </button>
                        </div>
                    </div>
                    <div className="flex flex-1 justify-center overflow-auto p-4 md:p-6">
                        <iframe
                            src={active.url}
                            title={active.name}
                            className={`h-full max-w-full rounded-lg bg-white shadow-2xl transition-all ${devices[device].width}`}
                        />
                    </div>
                </div>
            )}
        </div>
    );
}
