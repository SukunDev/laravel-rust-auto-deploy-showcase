import { Link, usePoll } from '@inertiajs/react';

import BrowserFrame from '../../components/BrowserFrame';
import StatusBadge from '../../components/StatusBadge';
import { FrameworkMark, primaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import { hostOf, timeAgo } from '../../lib/time';
import type { Deployment, Project } from '../../types/platform';

interface Card {
    project: Project;
    url: string;
    production: Deployment | null;
    latest: Deployment | null;
}

export default function Index({ projects }: { projects: Card[] }) {
    usePoll(5000, { only: ['projects'] });

    return (
        <AdminLayout
            title="Projects"
            actions={
                <Link href="/admin/projects/create" className={primaryButton}>
                    Add project
                </Link>
            }
        >
            {projects.length === 0 ? (
                <div className="rounded-lg border border-dashed border-line bg-white px-6 py-16 text-center">
                    <h2 className="text-lg font-semibold">No projects yet</h2>
                    <p className="mx-auto mt-1 max-w-sm text-sm text-ink-soft">
                        Import a repo from GitHub and Autodeploy will build it and serve it on its own subdomain.
                    </p>
                    <Link href="/admin/projects/create" className={`${primaryButton} mt-6`}>
                        Import your first repo
                    </Link>
                </div>
            ) : (
                <ul className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
                    {projects.map(({ project, url, production, latest }) => (
                        <li key={project.id}>
                            <Link
                                href={`/admin/projects/${project.slug}`}
                                className="group flex flex-col gap-3 rounded-lg focus-visible:outline-offset-4"
                            >
                                <BrowserFrame
                                    url={url}
                                    screenshot={production?.screenshot_url ?? null}
                                    className="transition-colors group-hover:border-ink-soft/40"
                                />
                                <div className="flex items-start justify-between gap-3">
                                    <div className="min-w-0">
                                        <h2 className="truncate font-semibold group-hover:underline">{project.name}</h2>
                                        <p className="truncate font-mono text-xs text-ink-soft">{hostOf(url)}</p>
                                    </div>
                                    <StatusBadge status={latest?.status ?? null} asleep={latest?.asleep} />
                                </div>
                                {latest && (
                                    <p className="flex items-center gap-2 truncate text-xs text-ink-soft">
                                        <FrameworkMark name={latest.framework} />
                                        <span className="truncate">
                                            {latest.commit_message ?? `Deploy ${latest.branch}`}
                                        </span>
                                        <span className="shrink-0">{timeAgo(latest.created_at)}</span>
                                    </p>
                                )}
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
        </AdminLayout>
    );
}
