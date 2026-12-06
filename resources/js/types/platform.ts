export type DeploymentStatus = 'queued' | 'building' | 'running' | 'failed' | 'superseded';

export type DeploymentEnvironment = 'production' | 'preview';

export type FrameworkName = 'next' | 'vite' | 'laravel' | 'laravel_rust' | 'static' | 'dockerfile';

export interface Project {
    id: number;
    name: string;
    slug: string;
    repo_url: string;
    github_repo: string | null;
    branch: string;
    description: string | null;
    framework: FrameworkName | null;
    root_directory: string | null;
    build_command: string | null;
    output_directory: string | null;
    /** Whether the public showcase page lists the project once it is live. */
    listed: boolean;
    /** The project's own Postgres database, if it has one. */
    database: string | null;
    created_at: string;
    updated_at: string;
}

export interface Deployment {
    id: number;
    status: DeploymentStatus;
    environment: DeploymentEnvironment;
    branch: string;
    framework: string | null;
    commit_sha: string | null;
    commit_message: string | null;
    error: string | null;
    rollback_of: number | null;
    asleep: boolean;
    url: string;
    screenshot_url: string | null;
    created_at: string;
    started_at: string | null;
    finished_at: string | null;
}

export interface Preset {
    framework: FrameworkName;
    label: string;
    build_command: string | null;
    output_directory: string | null;
}

export interface Variable {
    key: string;
    value: string;
    production: boolean;
    preview: boolean;
}

export interface SharedProps {
    name: string;
    status: string | null;
    /** A new deploy hook URL, flashed once right after it is made. */
    deploy_hook: string | null;
    user: { name: string; login: string | null; avatar_url: string | null } | null;
    [key: string]: unknown;
}
