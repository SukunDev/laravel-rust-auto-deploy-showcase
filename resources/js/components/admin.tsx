import { cn } from 'cn';
import type { ReactNode } from 'react';

import { Badge } from '@/components/ui/badge';
import { buttonVariants } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';

// Class names for native controls and links that look like shadcn's, where its components can't be used directly.
export const input =
    'h-9 w-full min-w-0 rounded-lg border border-input bg-card px-2.5 py-1 text-sm transition-colors outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-not-allowed disabled:opacity-50';

export const primaryButton = cn(buttonVariants({ size: 'lg' }));

export const secondaryButton = cn(buttonVariants({ variant: 'outline', size: 'lg' }), 'bg-card');

export const dangerButton = cn(buttonVariants({ variant: 'destructive', size: 'lg' }));

export function Field({
    label,
    hint,
    error,
    children,
}: {
    label: string;
    hint?: ReactNode;
    error?: string;
    children: ReactNode;
}) {
    return (
        <Label className="flex flex-col items-stretch gap-1.5">
            <span>{label}</span>
            {children}
            {hint && !error && <span className="text-xs font-normal text-muted-foreground">{hint}</span>}
            {error && <span className="text-xs font-normal text-destructive">{error}</span>}
        </Label>
    );
}

export function Panel({
    title,
    description,
    children,
    actions,
}: {
    title: string;
    description?: ReactNode;
    children: ReactNode;
    actions?: ReactNode;
}) {
    return (
        <Card>
            <CardHeader className="border-b">
                <CardTitle className="font-semibold">{title}</CardTitle>
                {description && <CardDescription>{description}</CardDescription>}
                {actions && <CardAction>{actions}</CardAction>}
            </CardHeader>
            <CardContent>{children}</CardContent>
        </Card>
    );
}

export function FrameworkMark({ name }: { name: string | null }) {
    if (!name) {
        return null;
    }

    return (
        <Badge variant="outline" className="font-mono text-[11px] text-muted-foreground">
            {name}
        </Badge>
    );
}
