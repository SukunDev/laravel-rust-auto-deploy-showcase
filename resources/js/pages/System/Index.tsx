import { HardDrive } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout';

interface ContainerStatus {
    name: string;
    host: string;
    state: string;
    status: string;
    memory: string | null;
    cpu: string | null;
}

interface DiskUsage {
    kind: string;
    count: string;
    size: string;
    reclaimable: string;
}

interface Props {
    /** Null when Docker could not be read. */
    containers: ContainerStatus[] | null;
    docker_disk: DiskUsage[] | null;
    host_disk: { total_bytes: number; free_bytes: number } | null;
    backup: { name: string; size_bytes: number } | null;
    databases: number;
}

const diskLabels: Record<string, string> = {
    Images: 'Images',
    Containers: 'Containers',
    'Local Volumes': 'Volumes',
    'Build Cache': 'Build cache',
};

function bytes(value: number): string {
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    let size = value;
    let unit = 0;
    while (size >= 1024 && unit < units.length - 1) {
        size /= 1024;
        unit += 1;
    }
    return `${size.toLocaleString('en-US', { maximumFractionDigits: 1 })} ${units[unit]}`;
}

function Unavailable() {
    return <p className="py-6 text-center text-sm text-muted-foreground">The app can't read from Docker.</p>;
}

export default function Index({ containers, docker_disk, host_disk, backup, databases }: Props) {
    const used = host_disk ? 1 - host_disk.free_bytes / host_disk.total_bytes : 0;
    const running = containers?.filter((container) => container.state === 'running').length ?? 0;

    return (
        <AdminLayout title="System">
            <div className="grid gap-4 md:grid-cols-3">
                <Card>
                    <CardHeader>
                        <CardDescription>App containers</CardDescription>
                        <CardTitle className="text-3xl font-semibold tabular-nums">
                            {containers ? `${running} / ${containers.length}` : '-'}
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="text-sm text-muted-foreground">running / total</CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardDescription className="flex items-center gap-1.5">
                            <HardDrive className="size-4" /> Server disk
                        </CardDescription>
                        <CardTitle className="text-3xl font-semibold tabular-nums">
                            {host_disk ? `${bytes(host_disk.free_bytes)} free` : '-'}
                        </CardTitle>
                    </CardHeader>
                    <CardContent>
                        {host_disk && (
                            <div className="flex flex-col gap-1.5 text-sm text-muted-foreground">
                                <div className="h-2 overflow-hidden rounded-full bg-muted">
                                    <div
                                        className={`h-full rounded-full ${used > 0.9 ? 'bg-destructive' : 'bg-primary'}`}
                                        style={{ width: `${Math.round(used * 100)}%` }}
                                    />
                                </div>
                                {Math.round(used * 100)}% of {bytes(host_disk.total_bytes)} used
                            </div>
                        )}
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardDescription>Database backup</CardDescription>
                        <CardTitle className="text-3xl font-semibold">
                            {backup ? backup.name.replace('.sql.gz', '') : databases > 0 ? 'None yet' : '-'}
                        </CardTitle>
                    </CardHeader>
                    <CardContent className="text-sm text-muted-foreground">
                        {backup
                            ? `${bytes(backup.size_bytes)}, ${databases} project ${databases === 1 ? 'database' : 'databases'}`
                            : databases > 0
                              ? 'The first backup runs at 02:30.'
                              : 'No project uses a database yet.'}
                    </CardContent>
                </Card>
            </div>

            <Card>
                <CardHeader className="border-b">
                    <CardTitle className="font-semibold">App containers</CardTitle>
                    <CardDescription>
                        Stopped containers include apps that are asleep (scale-to-zero). Each container's memory limit
                        comes from APP_MEMORY_LIMIT.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    {containers === null ? (
                        <Unavailable />
                    ) : containers.length === 0 ? (
                        <p className="py-6 text-center text-sm text-muted-foreground">No app containers yet.</p>
                    ) : (
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>Subdomain</TableHead>
                                    <TableHead>Status</TableHead>
                                    <TableHead>Memory</TableHead>
                                    <TableHead>CPU</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {containers.map((container) => (
                                    <TableRow key={container.name}>
                                        <TableCell>
                                            <p className="font-medium">{container.host}</p>
                                            <p className="font-mono text-xs text-muted-foreground">{container.name}</p>
                                        </TableCell>
                                        <TableCell>
                                            <Badge variant={container.state === 'running' ? 'secondary' : 'outline'}>
                                                {container.status}
                                            </Badge>
                                        </TableCell>
                                        <TableCell className="font-mono text-xs">{container.memory ?? '-'}</TableCell>
                                        <TableCell className="font-mono text-xs">{container.cpu ?? '-'}</TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                </CardContent>
            </Card>

            <Card>
                <CardHeader className="border-b">
                    <CardTitle className="font-semibold">Docker disk usage</CardTitle>
                    <CardDescription>
                        Old images are pruned after every deploy, and build cache unused for a week is cleared daily at
                        03:00.
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    {docker_disk === null ? (
                        <Unavailable />
                    ) : (
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>Type</TableHead>
                                    <TableHead>Count</TableHead>
                                    <TableHead>Size</TableHead>
                                    <TableHead>Reclaimable</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {docker_disk.map((row) => (
                                    <TableRow key={row.kind}>
                                        <TableCell className="font-medium">
                                            {diskLabels[row.kind] ?? row.kind}
                                        </TableCell>
                                        <TableCell className="tabular-nums">{row.count}</TableCell>
                                        <TableCell className="tabular-nums">{row.size}</TableCell>
                                        <TableCell className="text-muted-foreground tabular-nums">
                                            {row.reclaimable}
                                        </TableCell>
                                    </TableRow>
                                ))}
                            </TableBody>
                        </Table>
                    )}
                </CardContent>
            </Card>
        </AdminLayout>
    );
}
