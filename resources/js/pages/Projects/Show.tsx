import { Form, Link, usePoll } from '@inertiajs/react';

import LivePreview from '../../components/LivePreview';
import StatusBadge from '../../components/StatusBadge';
import { FrameworkMark, input, Panel, primaryButton, secondaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import { duration, hostOf, timeAgo } from '../../lib/time';
import type { Deployment, Project } from '../../types/platform';

interface Props {
    project: Project;
    url: string;
    production: Deployment | null;
    previews: Deployment[];
    deployments: Deployment[];
    rollback_target: number | null;
}

export default function Show({ project, url, production, previews, deployments, rollback_target }: Props) {
    usePoll(3000, { only: ['production', 'previews', 'deployments', 'rollback_target'] });

    const deploymentHref = (deployment: Deployment) => `/admin/projects/${project.slug}/deployments/${deployment.id}`;
    const repository = project.github_repo ? `https://github.com/${project.github_repo}` : project.repo_url;

    return (
        <AdminLayout
            title={project.name}
            back={{ href: '/admin/projects', label: 'All projects' }}
            actions={
                <div className="flex flex-wrap gap-2">
                    <Link href={`/admin/projects/${project.slug}/edit`} className={secondaryButton}>
                        Settings
                    </Link>
                    <Form action={`/admin/projects/${project.slug}/deployments`} method="post">
                        {({ processing }) => (
                            <button type="submit" disabled={processing} className={secondaryButton}>
                                Redeploy
                            </button>
                        )}
                    </Form>
                    <a href={url} target="_blank" rel="noreferrer" className={primaryButton}>
                        Visit
                    </a>
                </div>
            }
        >
            <section className="grid items-start gap-6 rounded-lg border border-line bg-white p-5 lg:grid-cols-[1.5fr_1fr]">
                {production ? (
                    <LivePreview url={production.url} screenshot={production.screenshot_url} />
                ) : (
                    <div className="flex aspect-[16/10] items-center justify-center rounded-lg border border-dashed border-line text-sm text-ink-soft">
                        No live production deployment yet.
                    </div>
                )}
                <div className="flex flex-col gap-5">
                    <div>
                        <h2 className="font-semibold">Production</h2>
                        <p className="text-sm text-ink-soft">The live version of the production branch.</p>
                    </div>
                    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2.5 text-sm">
                        <dt className="text-ink-soft">Domain</dt>
                        <dd className="truncate">
                            <a
                                href={url}
                                target="_blank"
                                rel="noreferrer"
                                className="font-mono text-xs text-nila hover:underline"
                            >
                                {hostOf(url)}
                            </a>
                        </dd>
                        <dt className="text-ink-soft">Status</dt>
                        <dd>
                            <StatusBadge
                                status={production?.status ?? deployments[0]?.status ?? null}
                                asleep={production?.asleep}
                            />
                        </dd>
                        <dt className="text-ink-soft">Repo</dt>
                        <dd className="truncate">
                            <a href={repository} target="_blank" rel="noreferrer" className="hover:underline">
                                {project.github_repo ?? project.repo_url}
                            </a>
                        </dd>
                        <dt className="text-ink-soft">Branch</dt>
                        <dd className="font-mono text-xs">{project.branch}</dd>
                        {production && (
                            <>
                                <dt className="text-ink-soft">Commit</dt>
                                <dd className="min-w-0">
                                    <span className="font-mono text-xs">{production.commit_sha}</span>
                                    {production.commit_message && (
                                        <p className="truncate text-xs text-ink-soft">{production.commit_message}</p>
                                    )}
                                </dd>
                                <dt className="text-ink-soft">Deployed</dt>
                                <dd>
                                    <Link href={deploymentHref(production)} className="hover:underline">
                                        {timeAgo(production.created_at)}
                                    </Link>
                                </dd>
                            </>
                        )}
                    </dl>
                </div>
            </section>

            <Panel
                title="Preview"
                description="Every non-production branch gets its own subdomain. Push to the branch, or deploy it manually here."
                actions={
                    <Form action={`/admin/projects/${project.slug}/deployments`} method="post" className="flex gap-2">
                        {({ processing, errors }) => (
                            <>
                                <input
                                    name="branch"
                                    aria-label="Branch"
                                    placeholder="branch-name"
                                    required
                                    className={`${input} w-44 font-mono`}
                                />
                                <button type="submit" disabled={processing} className={secondaryButton}>
                                    Deploy branch
                                </button>
                                {errors.branch && (
                                    <span className="self-center text-xs text-cabai">{errors.branch}</span>
                                )}
                            </>
                        )}
                    </Form>
                }
            >
                {previews.length === 0 ? (
                    <p className="text-sm text-ink-soft">No previews running.</p>
                ) : (
                    <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                        {previews.map((preview) => (
                            <li key={preview.id} className="flex flex-col gap-2">
                                <a
                                    href={preview.url}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="overflow-hidden rounded-md border border-line hover:border-ink-soft/40"
                                >
                                    {preview.screenshot_url ? (
                                        <img
                                            src={preview.screenshot_url}
                                            alt={`Preview ${preview.branch}`}
                                            className="aspect-[16/10] w-full object-cover object-top"
                                        />
                                    ) : (
                                        <div className="aspect-[16/10] bg-paper" />
                                    )}
                                </a>
                                <p className="truncate font-mono text-xs">{preview.branch}</p>
                                <Link
                                    href={deploymentHref(preview)}
                                    className="truncate text-xs text-nila hover:underline"
                                >
                                    {hostOf(preview.url)}
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </Panel>

            <section className="overflow-hidden rounded-lg border border-line bg-white">
                <h2 className="border-b border-line px-5 py-4 font-semibold">Deployment history</h2>
                <ul className="divide-y divide-line">
                    {deployments.map((deployment) => (
                        <li key={deployment.id} className="flex items-center hover:bg-paper">
                            <Link
                                href={deploymentHref(deployment)}
                                className="grid min-w-0 flex-1 items-center gap-x-4 gap-y-1 px-5 py-3 text-sm sm:grid-cols-[7rem_6.5rem_1fr_auto]"
                            >
                                <StatusBadge status={deployment.status} asleep={deployment.asleep} />
                                <span
                                    className={`w-fit rounded px-1.5 py-0.5 text-xs ${deployment.environment === 'production' ? 'bg-kunyit-soft text-ink' : 'bg-paper text-ink-soft'}`}
                                >
                                    {deployment.environment === 'production' ? 'Production' : 'Preview'}
                                </span>
                                <span className="min-w-0 truncate">
                                    <span className="font-mono text-xs text-ink-soft">{deployment.branch}</span>{' '}
                                    {deployment.rollback_of && (
                                        <span className="mr-1 rounded bg-paper px-1.5 py-0.5 text-xs text-ink-soft">
                                            Rollback to #{deployment.rollback_of}
                                        </span>
                                    )}
                                    {deployment.commit_message ??
                                        (deployment.error ? 'Failed before the commit was read' : '')}
                                </span>
                                <span className="flex items-center gap-3 text-xs text-ink-soft">
                                    <FrameworkMark name={deployment.framework} />
                                    {duration(deployment.started_at, deployment.finished_at)}
                                    <span>{timeAgo(deployment.created_at)}</span>
                                </span>
                            </Link>
                            {deployment.id === rollback_target && (
                                <Form
                                    action={`/admin/projects/${project.slug}/deployments/${deployment.id}/rollback`}
                                    method="post"
                                    onBefore={() =>
                                        confirm(
                                            `Roll production back to deployment #${deployment.id}? The previous image is reused without a rebuild.`,
                                        )
                                    }
                                    className="pr-4"
                                >
                                    {({ processing }) => (
                                        <button type="submit" disabled={processing} className={secondaryButton}>
                                            Rollback
                                        </button>
                                    )}
                                </Form>
                            )}
                        </li>
                    ))}
                </ul>
            </section>
        </AdminLayout>
    );
}
