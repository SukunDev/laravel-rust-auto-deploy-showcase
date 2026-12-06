import { Link, router, usePage } from '@inertiajs/react';
import { ExternalLink, LogOut, Rocket, Server } from 'lucide-react';
import type { ReactNode } from 'react';

import { Avatar, AvatarFallback, AvatarImage } from '@/components/ui/avatar';
import {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarGroupContent,
    SidebarHeader,
    SidebarInset,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarProvider,
    SidebarTrigger,
} from '@/components/ui/sidebar';
import { TooltipProvider } from '@/components/ui/tooltip';
import type { SharedProps } from '@/types/platform';

interface Props {
    title: string;
    children: ReactNode;
    /** Shown above the title, for pages that live inside a project. */
    back?: { href: string; label: string };
    actions?: ReactNode;
}

const navigation = [
    { href: '/admin/projects', label: 'Projects', icon: Rocket },
    { href: '/admin/system', label: 'System', icon: Server },
];

export default function AdminLayout({ title, back, actions, children }: Props) {
    const { props, url } = usePage<SharedProps>();
    const { status, user } = props;

    return (
        <TooltipProvider>
            <SidebarProvider className="font-ui">
                <Sidebar collapsible="icon">
                    <SidebarHeader>
                        <SidebarMenu>
                            <SidebarMenuItem>
                                <SidebarMenuButton size="lg" asChild>
                                    <Link href="/admin/projects">
                                        <span className="grid size-8 shrink-0 place-items-center rounded-md bg-sidebar-primary text-sm font-bold text-sidebar-primary-foreground">
                                            A
                                        </span>
                                        <span className="font-semibold tracking-tight">Autodeploy</span>
                                    </Link>
                                </SidebarMenuButton>
                            </SidebarMenuItem>
                        </SidebarMenu>
                    </SidebarHeader>
                    <SidebarContent>
                        <SidebarGroup>
                            <SidebarGroupContent>
                                <SidebarMenu>
                                    {navigation.map((item) => (
                                        <SidebarMenuItem key={item.href}>
                                            <SidebarMenuButton
                                                asChild
                                                isActive={url.startsWith(item.href)}
                                                tooltip={item.label}
                                            >
                                                <Link href={item.href}>
                                                    <item.icon />
                                                    <span>{item.label}</span>
                                                </Link>
                                            </SidebarMenuButton>
                                        </SidebarMenuItem>
                                    ))}
                                    <SidebarMenuItem>
                                        <SidebarMenuButton asChild tooltip="Showcase page">
                                            <a href="/" target="_blank" rel="noreferrer">
                                                <ExternalLink />
                                                <span>Showcase page</span>
                                            </a>
                                        </SidebarMenuButton>
                                    </SidebarMenuItem>
                                </SidebarMenu>
                            </SidebarGroupContent>
                        </SidebarGroup>
                    </SidebarContent>
                    {user && (
                        <SidebarFooter>
                            <SidebarMenu>
                                <SidebarMenuItem>
                                    <SidebarMenuButton size="lg" className="pointer-events-none">
                                        <Avatar className="size-8 rounded-md">
                                            {user.avatar_url && <AvatarImage src={user.avatar_url} alt="" />}
                                            <AvatarFallback className="rounded-md text-ink">
                                                {(user.login ?? user.name).slice(0, 1).toUpperCase()}
                                            </AvatarFallback>
                                        </Avatar>
                                        <span className="truncate">{user.login ?? user.name}</span>
                                    </SidebarMenuButton>
                                </SidebarMenuItem>
                                <SidebarMenuItem>
                                    <SidebarMenuButton tooltip="Sign out" onClick={() => router.delete('/logout')}>
                                        <LogOut />
                                        <span>Sign out</span>
                                    </SidebarMenuButton>
                                </SidebarMenuItem>
                            </SidebarMenu>
                        </SidebarFooter>
                    )}
                </Sidebar>

                <SidebarInset>
                    <header className="flex h-12 items-center gap-2 border-b bg-card px-4">
                        <SidebarTrigger className="-ml-1" />
                        <span className="truncate text-sm text-muted-foreground">{title}</span>
                    </header>

                    <div className="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-8">
                        <div className="flex flex-wrap items-end justify-between gap-4">
                            <div>
                                {back && (
                                    <Link
                                        href={back.href}
                                        className="text-sm text-muted-foreground hover:text-foreground"
                                    >
                                        ← {back.label}
                                    </Link>
                                )}
                                <h1 className="text-3xl font-semibold tracking-tight">{title}</h1>
                            </div>
                            {actions}
                        </div>
                        {status && (
                            <p
                                role="status"
                                className="rounded-md border border-jade/25 bg-jade/5 px-4 py-3 text-sm text-jade"
                            >
                                {status}
                            </p>
                        )}
                        {children}
                    </div>
                </SidebarInset>
            </SidebarProvider>
        </TooltipProvider>
    );
}
