import type { DeploymentStatus } from '../types/platform';

const styles: Record<DeploymentStatus, { dot: string; text: string; label: string }> = {
    queued: { dot: 'bg-ink-soft/40', text: 'text-ink-soft', label: 'Queued' },
    building: { dot: 'bg-kunyit animate-pulse', text: 'text-ink', label: 'Building' },
    running: { dot: 'bg-jade', text: 'text-jade', label: 'Live' },
    failed: { dot: 'bg-cabai', text: 'text-cabai', label: 'Failed' },
    superseded: { dot: 'bg-line', text: 'text-ink-soft/70', label: 'Superseded' },
};

const asleepStyle = { dot: 'bg-nila/40', text: 'text-ink-soft', label: 'Asleep' };

/** `asleep` marks a live deployment whose idle container was stopped until the next visit. */
export default function StatusBadge({ status, asleep = false }: { status: DeploymentStatus | null; asleep?: boolean }) {
    const style =
        status === 'running' && asleep
            ? asleepStyle
            : status
              ? styles[status]
              : { dot: 'bg-line', text: 'text-ink-soft/70', label: 'Not deployed' };

    return (
        <span
            title={status === 'running' && asleep ? 'Stopped while idle; wakes up on the next visit' : undefined}
            className={`inline-flex items-center gap-1.5 text-sm font-medium ${style.text}`}
        >
            <span className={`size-2 rounded-full ${style.dot}`} />
            {style.label}
        </span>
    );
}
