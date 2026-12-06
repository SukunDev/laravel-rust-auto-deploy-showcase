import { usePage } from '@inertiajs/react';

import type { SharedProps } from '../../types/platform';

export default function Login({ configured }: { configured: boolean }) {
    const { status } = usePage<SharedProps>().props;

    return (
        <div className="grid min-h-screen bg-ink font-ui text-white lg:grid-cols-[1.1fr_1fr]">
            <section className="flex flex-col justify-between p-8 lg:p-14">
                <span className="flex items-center gap-2 font-semibold tracking-tight">
                    <span className="grid size-7 place-items-center rounded bg-kunyit text-sm font-bold text-ink">
                        A
                    </span>
                    Autodeploy
                </span>
                <div className="max-w-md py-16">
                    <h1 className="text-4xl leading-tight font-semibold tracking-tight lg:text-5xl">
                        From a GitHub repo to a live site in one click.
                    </h1>
                    <p className="mt-5 text-lg text-white/70">
                        Import a repo, set your environment variables, and Autodeploy builds it and deploys it to its
                        own subdomain. Every branch gets its own preview.
                    </p>
                </div>
                <p className="text-sm text-white/40">Self-hosted deploys with Docker and Caddy</p>
            </section>

            <section className="flex items-center justify-center bg-paper p-8 text-ink">
                <div className="w-full max-w-sm">
                    <h2 className="text-2xl font-semibold tracking-tight">Sign in to the dashboard</h2>
                    <p className="mt-2 text-sm text-ink-soft">
                        Only GitHub accounts on the admin allowlist can sign in.
                    </p>

                    {status && (
                        <p
                            role="alert"
                            className="mt-6 rounded-md border border-cabai/30 bg-cabai/5 px-4 py-3 text-sm text-cabai"
                        >
                            {status}
                        </p>
                    )}

                    {configured ? (
                        <a
                            href="/auth/github/redirect"
                            className="mt-8 flex w-full items-center justify-center gap-3 rounded-md bg-ink px-4 py-3 font-medium text-white hover:bg-nila"
                        >
                            <svg viewBox="0 0 16 16" aria-hidden className="size-5 fill-current">
                                <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" />
                            </svg>
                            Continue with GitHub
                        </a>
                    ) : (
                        <p className="mt-8 rounded-md border border-line bg-white px-4 py-3 text-sm text-ink-soft">
                            The GitHub App is not configured yet. Set{' '}
                            <code className="font-mono">GITHUB_CLIENT_ID</code> and{' '}
                            <code className="font-mono">GITHUB_CLIENT_SECRET</code> in{' '}
                            <code className="font-mono">.env</code>.
                        </p>
                    )}
                </div>
            </section>
        </div>
    );
}
