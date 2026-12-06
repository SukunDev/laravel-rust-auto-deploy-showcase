import { Form, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import EnvEditor, { emptyVariable } from '../../components/EnvEditor';
import { dangerButton, Field, input, Panel, primaryButton, secondaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import type { Preset, Project, SharedProps, Variable } from '../../types/platform';

interface StoredVariable extends Variable {
    id: number;
}

interface Props {
    project: Project;
    url: string;
    variables: StoredVariable[];
    presets: Preset[];
    webhook_url: string;
    has_deploy_hook: boolean;
    /** GitHub username whose access clones the repository. */
    owner: string | null;
    is_owner: boolean;
}

export default function Edit({ project, variables, presets, webhook_url, has_deploy_hook, owner, is_owner }: Props) {
    const [revealed, setRevealed] = useState<number[]>([]);
    const [copied, setCopied] = useState(false);
    const newHook = usePage<SharedProps>().props.deploy_hook;

    const settings = useForm({
        name: project.name,
        branch: project.branch,
        description: project.description ?? '',
        framework: project.framework ?? '',
        root_directory: project.root_directory ?? '',
        build_command: project.build_command ?? '',
        output_directory: project.output_directory ?? '',
        listed: project.listed,
    });

    const additions = useForm({ variables: [emptyVariable()] as Variable[] });
    const preset = presets.find((option) => option.framework === settings.data.framework);
    const additionErrors = additions.errors as Record<string, string>;

    return (
        <AdminLayout title="Settings" back={{ href: `/admin/projects/${project.slug}`, label: project.name }}>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    settings.transform((data) => ({ ...data, framework: data.framework || null }));
                    settings.put(`/admin/projects/${project.slug}`, { preserveScroll: true });
                }}
            >
                <Panel
                    title="Project & build"
                    description="Changes apply from the next deployment."
                    actions={
                        <button type="submit" disabled={settings.processing} className={primaryButton}>
                            Save settings
                        </button>
                    }
                >
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Project name" error={settings.errors.name}>
                            <input
                                className={input}
                                value={settings.data.name}
                                onChange={(event) => settings.setData('name', event.target.value)}
                            />
                        </Field>
                        <Field label="Production branch" error={settings.errors.branch}>
                            <input
                                className={`${input} font-mono`}
                                value={settings.data.branch}
                                onChange={(event) => settings.setData('branch', event.target.value)}
                            />
                        </Field>
                        <div className="flex flex-col gap-3 sm:col-span-2">
                            <Field
                                label="Description"
                                error={settings.errors.description}
                                hint="Shown on the showcase page."
                            >
                                <textarea
                                    rows={2}
                                    className={input}
                                    value={settings.data.description}
                                    onChange={(event) => settings.setData('description', event.target.value)}
                                />
                            </Field>
                            <label className="flex items-start gap-2 text-sm">
                                <input
                                    type="checkbox"
                                    className="mt-0.5"
                                    checked={settings.data.listed}
                                    onChange={(event) => settings.setData('listed', event.target.checked)}
                                />
                                <span>
                                    <span className="font-medium">Show on the showcase page</span>
                                    <span className="block text-xs text-muted-foreground">
                                        Lists the live production site on the public homepage.
                                    </span>
                                    {settings.errors.listed && (
                                        <span className="block text-xs text-destructive">{settings.errors.listed}</span>
                                    )}
                                </span>
                            </label>
                        </div>
                        <Field label="Framework" error={settings.errors.framework}>
                            <select
                                className={input}
                                value={settings.data.framework}
                                onChange={(event) => settings.setData('framework', event.target.value)}
                            >
                                <option value="">Auto-detect</option>
                                {presets.map((option) => (
                                    <option key={option.framework} value={option.framework}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <Field label="Root directory" error={settings.errors.root_directory}>
                            <input
                                className={`${input} font-mono`}
                                placeholder="./"
                                value={settings.data.root_directory}
                                onChange={(event) => settings.setData('root_directory', event.target.value)}
                            />
                        </Field>
                        <Field label="Build command" error={settings.errors.build_command}>
                            <input
                                className={`${input} font-mono`}
                                placeholder={preset?.build_command ?? 'Template default'}
                                value={settings.data.build_command}
                                onChange={(event) => settings.setData('build_command', event.target.value)}
                            />
                        </Field>
                        <Field label="Output directory" error={settings.errors.output_directory}>
                            <input
                                className={`${input} font-mono`}
                                placeholder={preset?.output_directory ?? 'Template default'}
                                value={settings.data.output_directory}
                                onChange={(event) => settings.setData('output_directory', event.target.value)}
                            />
                        </Field>
                    </div>
                </Panel>
            </form>

            <Panel title="Environment variables" description="Stored encrypted. Redeploy to apply changes.">
                {variables.length > 0 && (
                    <ul className="mb-6 divide-y divide-line rounded-md border border-line">
                        {variables.map((variable) => (
                            <li
                                key={variable.id}
                                className="grid items-center gap-2 px-4 py-2.5 text-sm sm:grid-cols-[1fr_1.4fr_auto]"
                            >
                                <span className="truncate font-mono">{variable.key}</span>
                                <button
                                    type="button"
                                    className="truncate text-left font-mono text-ink-soft"
                                    onClick={() =>
                                        setRevealed(
                                            revealed.includes(variable.id)
                                                ? revealed.filter((id) => id !== variable.id)
                                                : [...revealed, variable.id],
                                        )
                                    }
                                >
                                    {revealed.includes(variable.id) ? variable.value : '••••••••  reveal'}
                                </button>
                                <span className="flex items-center gap-3 text-xs text-ink-soft">
                                    {[variable.production && 'Production', variable.preview && 'Preview']
                                        .filter(Boolean)
                                        .join(', ')}
                                    <button
                                        type="button"
                                        className="text-cabai hover:underline"
                                        onClick={() =>
                                            router.delete(
                                                `/admin/projects/${project.slug}/environment-variables/${variable.id}`,
                                                { preserveScroll: true },
                                            )
                                        }
                                    >
                                        Remove
                                    </button>
                                </span>
                            </li>
                        ))}
                    </ul>
                )}
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        additions.transform((data) => ({
                            variables: data.variables.filter((variable) => variable.key.trim() !== ''),
                        }));
                        additions.post(`/admin/projects/${project.slug}/environment-variables`, {
                            preserveScroll: true,
                            onSuccess: () => additions.setData('variables', [emptyVariable()]),
                        });
                    }}
                    className="flex flex-col gap-4"
                >
                    <EnvEditor
                        prefix="variables"
                        variables={additions.data.variables}
                        errors={additionErrors}
                        onChange={(next) => additions.setData('variables', next)}
                    />
                    <div>
                        <button type="submit" disabled={additions.processing} className={secondaryButton}>
                            Save variables
                        </button>
                    </div>
                </form>
            </Panel>

            <Panel
                title="Auto-deploy from GitHub"
                description="Pushing to the production branch redeploys it, pushing to any other branch creates a preview, and deleting a branch takes its preview down."
            >
                {project.github_repo ? (
                    <div className="flex flex-col gap-3 text-sm">
                        <p>
                            Active for <span className="font-mono">{project.github_repo}</span> via the GitHub App
                            webhook at <span className="font-mono text-ink-soft">{webhook_url}</span>.
                        </p>
                        <p className="text-ink-soft">
                            The repo is cloned with the GitHub access of{' '}
                            {owner ? <span className="font-mono">@{owner}</span> : 'an owner who no longer exists'}.
                            {!is_owner && ' If that access is revoked, deploys of a private repo will fail.'}
                        </p>
                        {!is_owner && (
                            <Form
                                action={`/admin/projects/${project.slug}/owner`}
                                method="put"
                                options={{ preserveScroll: true }}
                            >
                                <button type="submit" className={secondaryButton}>
                                    Use my GitHub access
                                </button>
                            </Form>
                        )}
                    </div>
                ) : (
                    <p className="text-sm text-ink-soft">
                        This project was imported from a URL, so it only deploys manually with the Redeploy button.
                    </p>
                )}
            </Panel>

            <Panel
                title="Database"
                description="A dedicated Postgres database on the platform server. Its connection details are injected as production environment variables (DB_*, DATABASE_URL)."
            >
                <div className="flex flex-col gap-3 text-sm">
                    {project.database ? (
                        <>
                            <p>
                                Database <span className="font-mono">{project.database}</span> is active. Laravel apps
                                run migrations automatically when the container starts; seeders don't run, because the
                                data is persistent.
                            </p>
                            <Form
                                action={`/admin/projects/${project.slug}/database`}
                                method="delete"
                                options={{ preserveScroll: true }}
                                onBefore={() =>
                                    confirm(
                                        `Delete database ${project.database} and ALL of its data? This cannot be undone.`,
                                    )
                                }
                            >
                                <button type="submit" className={dangerButton}>
                                    Delete database
                                </button>
                            </Form>
                        </>
                    ) : (
                        <>
                            <p className="text-ink-soft">
                                Without a database, the Laravel template uses SQLite seeded on every deploy, so demo
                                data always resets. Use a database if the data needs to persist.
                            </p>
                            <Form
                                action={`/admin/projects/${project.slug}/database`}
                                method="post"
                                options={{ preserveScroll: true }}
                            >
                                <button type="submit" className={secondaryButton}>
                                    Create Postgres database
                                </button>
                            </Form>
                        </>
                    )}
                </div>
            </Panel>

            <Panel
                title="Deploy hook"
                description="A secret URL that redeploys the production branch when it receives a POST, e.g. from a CMS, a cron job, or a repo outside GitHub."
            >
                <div className="flex flex-col gap-3 text-sm">
                    {newHook ? (
                        <div className="flex flex-col gap-2 rounded-lg border border-kunyit bg-kunyit/10 p-3">
                            <p className="font-medium">Copy it now. This URL won't be shown again.</p>
                            <div className="flex gap-2">
                                <input readOnly value={newHook} className={`${input} font-mono text-xs`} />
                                <button
                                    type="button"
                                    className={secondaryButton}
                                    onClick={() => {
                                        void navigator.clipboard.writeText(newHook).then(() => setCopied(true));
                                    }}
                                >
                                    {copied ? 'Copied' : 'Copy'}
                                </button>
                            </div>
                            <code className="font-mono text-xs text-ink-soft">curl -X POST {newHook}</code>
                        </div>
                    ) : (
                        <p className="text-ink-soft">
                            {has_deploy_hook
                                ? 'Deploy hook is active. Regenerate it if the URL is lost or leaked; the old URL stops working immediately.'
                                : 'No deploy hook yet.'}
                        </p>
                    )}
                    <div className="flex gap-2">
                        <Form
                            action={`/admin/projects/${project.slug}/deploy-hook`}
                            method="post"
                            options={{ preserveScroll: true }}
                            onBefore={() =>
                                !has_deploy_hook ||
                                confirm('Generate a new URL? The old URL stops working immediately.')
                            }
                            onSuccess={() => setCopied(false)}
                        >
                            <button type="submit" className={secondaryButton}>
                                {has_deploy_hook ? 'Regenerate' : 'Create deploy hook'}
                            </button>
                        </Form>
                        {has_deploy_hook && (
                            <Form
                                action={`/admin/projects/${project.slug}/deploy-hook`}
                                method="delete"
                                options={{ preserveScroll: true }}
                                onBefore={() => confirm('Revoke the deploy hook? Requests to this URL will get a 404.')}
                            >
                                <button type="submit" className={dangerButton}>
                                    Revoke
                                </button>
                            </Form>
                        )}
                    </div>
                </div>
            </Panel>

            <Panel
                title="Delete project"
                description="Its containers, subdomain route, and deployment history are deleted too."
            >
                <Form
                    action={`/admin/projects/${project.slug}`}
                    method="delete"
                    onBefore={() => confirm(`Delete ${project.name} and all of its deployments?`)}
                >
                    <button type="submit" className={dangerButton}>
                        Delete {project.name}
                    </button>
                </Form>
            </Panel>
        </AdminLayout>
    );
}
