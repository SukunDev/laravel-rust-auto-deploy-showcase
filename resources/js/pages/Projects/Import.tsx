import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { input, Panel, primaryButton, secondaryButton } from '../../components/admin';
import AdminLayout from '../../layouts/AdminLayout';
import { timeAgo } from '../../lib/time';

interface Installation {
    id: number;
    account: string;
    avatar_url: string | null;
}

interface Repository {
    id: number;
    name: string;
    full_name: string;
    private: boolean;
    default_branch: string;
    pushed_at: string | null;
    language: string | null;
}

interface Props {
    installations: Installation[];
    installation: number | null;
    repositories: Repository[];
    install_url: string | null;
    error: string | null;
}

export default function Import({ installations, installation, repositories, install_url, error }: Props) {
    const [search, setSearch] = useState('');
    const [url, setUrl] = useState('');

    const shown = repositories.filter((repository) =>
        repository.full_name.toLowerCase().includes(search.toLowerCase()),
    );

    return (
        <AdminLayout title="New project" back={{ href: '/admin/projects', label: 'All projects' }}>
            <div className="grid items-start gap-6 lg:grid-cols-[1.6fr_1fr]">
                <Panel
                    title="Import from GitHub"
                    description="Repos the Autodeploy GitHub App can access, most recently pushed first."
                    actions={
                        install_url && (
                            <a href={install_url} target="_blank" rel="noreferrer" className={secondaryButton}>
                                Manage repo access
                            </a>
                        )
                    }
                >
                    {error ? (
                        <p className="rounded-md border border-cabai/30 bg-cabai/5 px-4 py-3 text-sm text-cabai">
                            Couldn't load repositories: {error}
                        </p>
                    ) : installations.length === 0 ? (
                        <div className="py-8 text-center">
                            <p className="font-medium">The GitHub App isn't installed on any account yet.</p>
                            <p className="mt-1 text-sm text-ink-soft">
                                Install it, then choose which repos can be deployed.
                            </p>
                            {install_url && (
                                <a href={install_url} className={`${primaryButton} mt-5`}>
                                    Install GitHub App
                                </a>
                            )}
                        </div>
                    ) : (
                        <div className="flex flex-col gap-4">
                            <div className="flex gap-2">
                                <select
                                    aria-label="GitHub account"
                                    className={`${input} w-auto`}
                                    value={installation ?? ''}
                                    onChange={(event) =>
                                        router.get(
                                            '/admin/projects/create',
                                            { installation: event.target.value },
                                            { preserveState: false },
                                        )
                                    }
                                >
                                    {installations.map((option) => (
                                        <option key={option.id} value={option.id}>
                                            {option.account}
                                        </option>
                                    ))}
                                </select>
                                <input
                                    type="search"
                                    aria-label="Search repos"
                                    className={input}
                                    placeholder="Search repos…"
                                    value={search}
                                    onChange={(event) => setSearch(event.target.value)}
                                />
                            </div>
                            <ul className="divide-y divide-line rounded-md border border-line">
                                {shown.length === 0 && (
                                    <li className="px-4 py-6 text-center text-sm text-ink-soft">No matching repos.</li>
                                )}
                                {shown.map((repository) => (
                                    <li
                                        key={repository.id}
                                        className="flex items-center justify-between gap-4 px-4 py-3"
                                    >
                                        <div className="min-w-0">
                                            <p className="flex items-center gap-2 truncate font-medium">
                                                {repository.name}
                                                {repository.private && (
                                                    <span className="rounded border border-line px-1.5 text-[11px] font-normal text-ink-soft">
                                                        private
                                                    </span>
                                                )}
                                            </p>
                                            <p className="truncate text-xs text-ink-soft">
                                                {[
                                                    repository.language,
                                                    repository.pushed_at && `pushed ${timeAgo(repository.pushed_at)}`,
                                                ]
                                                    .filter(Boolean)
                                                    .join(', ')}
                                            </p>
                                        </div>
                                        <Link
                                            href={`/admin/projects/create?repo=${encodeURIComponent(repository.full_name)}`}
                                            className={secondaryButton}
                                        >
                                            Import
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </div>
                    )}
                </Panel>

                <Panel
                    title="Other public repo"
                    description="Have a public Git URL outside the GitHub App? Paste it here."
                >
                    <form
                        className="flex flex-col gap-3"
                        onSubmit={(event) => {
                            event.preventDefault();
                            router.get('/admin/projects/create', { url });
                        }}
                    >
                        <input
                            aria-label="Repo URL"
                            className={input}
                            placeholder="https://github.com/user/repo.git"
                            value={url}
                            onChange={(event) => setUrl(event.target.value)}
                        />
                        <button type="submit" disabled={!url} className={secondaryButton}>
                            Continue
                        </button>
                    </form>
                </Panel>
            </div>
        </AdminLayout>
    );
}
