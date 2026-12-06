import { Link, usePoll } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import LivePreview from '../../components/LivePreview';
import StatusBadge from '../../components/StatusBadge';
import { FrameworkMark, primaryButton, secondaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import { duration, hostOf, timeAgo } from '../../lib/time';
import type { Deployment, Project } from '../../types/platform';

interface Props {
    project: Project;
    deployment: Deployment;
    log: string;
    first: boolean;
}

/** The build's stages, in order, with the log line that marks each one starting. */
const stages = [
    { label: 'Clone repo', marker: '→ Clone' },
    { label: 'Build image', marker: '→ Build image' },
    { label: 'Run container', marker: '→ Run container' },
    { label: 'Route subdomain', marker: '→ Route subdomain' },
];

export default function Show({ project, deployment, log, first }: Props) {
    const busy = deployment.status === 'queued' || deployment.status === 'building';
    const logBox = useRef<HTMLPreElement>(null);

    usePoll(1500, { only: ['deployment', 'log'] }, { autoStart: busy });

    useEffect(() => {
        logBox.current?.scrollTo({ top: logBox.current.scrollHeight });
    }, [log]);

    const reached = stages.reduce((last, stage, index) => (log.includes(stage.marker) ? index : last), -1);

    return (
        <AdminLayout
            title={deployment.environment === 'production' ? 'Deploy production' : `Preview ${deployment.branch}`}
            back={{ href: `/admin/projects/${project.slug}`, label: project.name }}
            actions={<StatusBadge status={deployment.status} asleep={deployment.asleep} />}
        >
            {first && deployment.status === 'running' && (
                <section className="flex flex-wrap items-center justify-between gap-4 rounded-lg bg-ink px-6 py-5 text-white">
                    <div>
                        <h2 className="text-xl font-semibold">{project.name} is live.</h2>
                        <p className="mt-1 text-sm text-white/70">
                            Every push to <span className="font-mono">{project.branch}</span> redeploys it
                            automatically.
                        </p>
                    </div>
                    <div className="flex gap-2">
                        <a href={deployment.url} target="_blank" rel="noreferrer" className={primaryButton}>
                            Visit {hostOf(deployment.url)}
                        </a>
                        <Link
                            href={`/admin/projects/${project.slug}`}
                            className="rounded-md px-4 py-2 text-sm font-medium text-white/80 hover:text-white"
                        >
                            Go to project
                        </Link>
                    </div>
                </section>
            )}

            <div className="grid items-start gap-6 lg:grid-cols-[1fr_18rem]">
                <section className="overflow-hidden rounded-lg bg-ink text-white">
                    <ol className="grid grid-cols-2 border-b border-white/10 sm:grid-cols-4">
                        {stages.map((stage, index) => {
                            const finished = deployment.status === 'running' || deployment.status === 'superseded';
                            const done = finished || index < reached;
                            const active = index === Math.max(reached, 0) && busy;
                            const failed = deployment.status === 'failed' && index === Math.max(reached, 0);

                            return (
                                <li key={stage.label} className="flex items-center gap-2 px-4 py-3 text-sm">
                                    <span
                                        className={`grid size-5 shrink-0 place-items-center rounded-full text-[11px] font-semibold ${
                                            done
                                                ? 'bg-jade text-white'
                                                : failed
                                                  ? 'bg-cabai text-white'
                                                  : active
                                                    ? 'animate-pulse bg-kunyit text-ink'
                                                    : 'bg-white/10 text-white/50'
                                        }`}
                                    >
                                        {done ? '✓' : failed ? '!' : index + 1}
                                    </span>
                                    <span className={done || active || failed ? 'text-white' : 'text-white/50'}>
                                        {stage.label}
                                    </span>
                                </li>
                            );
                        })}
                    </ol>
                    <pre
                        ref={logBox}
                        className="h-[28rem] overflow-auto p-5 font-mono text-xs leading-relaxed whitespace-pre-wrap text-white/85"
                    >
                        {log || 'Waiting for a worker to pick up this deployment…'}
                    </pre>
                </section>

                <aside className="flex flex-col gap-4 rounded-lg border border-line bg-white p-5">
                    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2.5 text-sm">
                        <dt className="text-ink-soft">URL</dt>
                        <dd className="truncate">
                            <a
                                href={deployment.url}
                                target="_blank"
                                rel="noreferrer"
                                className="font-mono text-xs text-nila hover:underline"
                            >
                                {hostOf(deployment.url)}
                            </a>
                        </dd>
                        <dt className="text-ink-soft">Branch</dt>
                        <dd className="truncate font-mono text-xs">{deployment.branch}</dd>
                        <dt className="text-ink-soft">Commit</dt>
                        <dd className="min-w-0">
                            <span className="font-mono text-xs">{deployment.commit_sha ?? '—'}</span>
                            {deployment.commit_message && (
                                <p className="truncate text-xs text-ink-soft">{deployment.commit_message}</p>
                            )}
                        </dd>
                        <dt className="text-ink-soft">Framework</dt>
                        <dd>
                            <FrameworkMark name={deployment.framework} />
                        </dd>
                        <dt className="text-ink-soft">Duration</dt>
                        <dd>{duration(deployment.started_at, deployment.finished_at) ?? '—'}</dd>
                        <dt className="text-ink-soft">Created</dt>
                        <dd>{timeAgo(deployment.created_at)}</dd>
                    </dl>
                    {deployment.status === 'failed' && (
                        <Link
                            href={`/admin/projects/${project.slug}/deployments`}
                            method="post"
                            data={{ branch: deployment.branch }}
                            as="button"
                            className={secondaryButton}
                        >
                            Retry deploy
                        </Link>
                    )}
                </aside>
            </div>

            {deployment.error && (
                <p role="alert" className="rounded-md border border-cabai/30 bg-cabai/5 px-4 py-3 text-sm text-cabai">
                    {deployment.error}
                </p>
            )}

            {deployment.status === 'running' && (
                <section className="flex flex-col gap-3">
                    <h2 className="text-lg font-semibold">Preview</h2>
                    <LivePreview url={deployment.url} screenshot={deployment.screenshot_url} />
                </section>
            )}
        </AdminLayout>
    );
}
