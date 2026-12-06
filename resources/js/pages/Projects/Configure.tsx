import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import EnvEditor, { emptyVariable } from '../../components/EnvEditor';
import { Field, input, Panel, primaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import type { FrameworkName, Preset, Variable } from '../../types/platform';

interface Source {
    name: string;
    full_name: string | null;
    clone_url: string;
    default_branch: string;
    private: boolean;
}

interface Props {
    source: Source;
    detected: FrameworkName | null;
    /** Read from the repo's lockfile; null when it has no package.json or was not read. */
    package_manager: string | null;
    presets: Preset[];
    slug: string;
    domain: string;
}

export default function Configure({ source, detected, package_manager, presets, slug, domain }: Props) {
    const [advanced, setAdvanced] = useState(false);

    const form = useForm({
        name: source.name,
        slug,
        repo_url: source.clone_url,
        github_repo: source.full_name,
        branch: source.default_branch,
        description: '',
        framework: detected ?? '',
        root_directory: '',
        build_command: '',
        output_directory: '',
        environment: [emptyVariable()] as Variable[],
    });

    const preset = presets.find((option) => option.framework === form.data.framework);
    const errors = form.errors as Record<string, string>;
    const buildHint =
        preset?.build_command && package_manager
            ? `${package_manager} run build (${package_manager} detected from the repo)`
            : preset?.build_command;

    const submit = () => {
        form.transform((data) => ({
            ...data,
            framework: data.framework || null,
            environment: data.environment.filter((variable) => variable.key.trim() !== ''),
        }));
        form.post('/admin/projects');
    };

    return (
        <AdminLayout title="Configure & deploy" back={{ href: '/admin/projects/create', label: 'Choose another repo' }}>
            <form
                className="grid items-start gap-6 lg:grid-cols-[1fr_20rem]"
                onSubmit={(event) => {
                    event.preventDefault();
                    submit();
                }}
            >
                <div className="flex flex-col gap-6">
                    <Panel title="Project" description={source.full_name ?? source.clone_url}>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Field label="Project name" error={errors.name}>
                                <input
                                    className={input}
                                    value={form.data.name}
                                    onChange={(event) => form.setData('name', event.target.value)}
                                />
                            </Field>
                            <Field
                                label="Subdomain"
                                error={errors.slug}
                                hint={
                                    <>
                                        Live at{' '}
                                        <span className="font-mono text-ink">
                                            {form.data.slug || '…'}.{domain}
                                        </span>
                                    </>
                                }
                            >
                                <input
                                    className={`${input} font-mono`}
                                    value={form.data.slug}
                                    onChange={(event) => form.setData('slug', event.target.value.toLowerCase())}
                                />
                            </Field>
                            <Field
                                label="Framework"
                                error={errors.framework}
                                hint={
                                    detected
                                        ? `Auto-detected: ${presets.find((option) => option.framework === detected)?.label}`
                                        : 'Leave empty to detect at build time'
                                }
                            >
                                <select
                                    className={input}
                                    value={form.data.framework}
                                    onChange={(event) => form.setData('framework', event.target.value)}
                                >
                                    <option value="">Auto-detect</option>
                                    {presets.map((option) => (
                                        <option key={option.framework} value={option.framework}>
                                            {option.label}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <Field
                                label="Production branch"
                                error={errors.branch}
                                hint="Pushes to other branches become previews."
                            >
                                <input
                                    className={`${input} font-mono`}
                                    value={form.data.branch}
                                    onChange={(event) => form.setData('branch', event.target.value)}
                                />
                            </Field>
                            <div className="sm:col-span-2">
                                <Field
                                    label="Description"
                                    error={errors.description}
                                    hint="Shown on the showcase page."
                                >
                                    <textarea
                                        rows={2}
                                        className={input}
                                        placeholder="Coffee shop landing page with a menu and reservations"
                                        value={form.data.description}
                                        onChange={(event) => form.setData('description', event.target.value)}
                                    />
                                </Field>
                            </div>
                        </div>

                        <button
                            type="button"
                            aria-expanded={advanced}
                            className="mt-5 text-sm font-medium text-nila hover:underline"
                            onClick={() => setAdvanced(!advanced)}
                        >
                            {advanced ? 'Hide build settings' : 'Build settings'}
                        </button>
                        {advanced && (
                            <div className="mt-4 grid gap-4 border-t border-line pt-4 sm:grid-cols-3">
                                <Field
                                    label="Root directory"
                                    error={errors.root_directory}
                                    hint="The app's folder inside the repo."
                                >
                                    <input
                                        className={`${input} font-mono`}
                                        placeholder="./"
                                        value={form.data.root_directory}
                                        onChange={(event) => form.setData('root_directory', event.target.value)}
                                    />
                                </Field>
                                <Field label="Build command" error={errors.build_command}>
                                    <input
                                        className={`${input} font-mono`}
                                        placeholder={buildHint ?? 'Not used'}
                                        disabled={!preset?.build_command}
                                        value={form.data.build_command}
                                        onChange={(event) => form.setData('build_command', event.target.value)}
                                    />
                                </Field>
                                <Field label="Output directory" error={errors.output_directory}>
                                    <input
                                        className={`${input} font-mono`}
                                        placeholder={preset?.output_directory ?? 'Not used'}
                                        disabled={!preset?.output_directory}
                                        value={form.data.output_directory}
                                        onChange={(event) => form.setData('output_directory', event.target.value)}
                                    />
                                </Field>
                            </div>
                        )}
                    </Panel>

                    <Panel
                        title="Environment variables"
                        description="Available at build time and at runtime. Stored encrypted."
                    >
                        <EnvEditor
                            prefix="environment"
                            variables={form.data.environment}
                            errors={errors}
                            onChange={(variables) => form.setData('environment', variables)}
                        />
                    </Panel>
                </div>

                <aside className="flex flex-col gap-4 rounded-lg border border-line bg-white p-5 lg:sticky lg:top-6">
                    <h2 className="font-semibold">Summary</h2>
                    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
                        <dt className="text-ink-soft">Repo</dt>
                        <dd className="truncate">{source.full_name ?? source.name}</dd>
                        <dt className="text-ink-soft">Branch</dt>
                        <dd className="truncate font-mono">{form.data.branch}</dd>
                        <dt className="text-ink-soft">Framework</dt>
                        <dd>{preset?.label ?? 'Auto'}</dd>
                        <dt className="text-ink-soft">Visibility</dt>
                        <dd>{source.private ? 'Private' : 'Public'}</dd>
                    </dl>
                    <button type="submit" disabled={form.processing} className={`${primaryButton} w-full py-2.5`}>
                        {form.processing ? 'Preparing…' : 'Deploy'}
                    </button>
                </aside>
            </form>
        </AdminLayout>
    );
}
