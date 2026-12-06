import type { ClipboardEvent } from 'react';

import type { Variable } from '../types/platform';
import { input } from './admin';

interface Props {
    variables: Variable[];
    onChange: (variables: Variable[]) => void;
    errors?: Record<string, string>;
    prefix: string;
}

export const emptyVariable = (): Variable => ({ key: '', value: '', production: true, preview: true });

/** Parses `KEY=value` lines, so a whole `.env` file can be pasted into a key field at once. */
function parseDotenv(text: string): Variable[] {
    return text
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter((line) => line && !line.startsWith('#') && line.includes('='))
        .map((line) => {
            const [key, ...rest] = line.replace(/^export\s+/, '').split('=');
            const value = rest
                .join('=')
                .trim()
                .replace(/^(['"])(.*)\1$/, '$2');

            return { ...emptyVariable(), key: key.trim(), value };
        });
}

export default function EnvEditor({ variables, onChange, errors = {}, prefix }: Props) {
    const update = (index: number, changes: Partial<Variable>) =>
        onChange(variables.map((variable, position) => (position === index ? { ...variable, ...changes } : variable)));

    const paste = (index: number, event: ClipboardEvent<HTMLInputElement>) => {
        const parsed = parseDotenv(event.clipboardData.getData('text'));

        if (parsed.length > 1 || (parsed.length === 1 && event.clipboardData.getData('text').includes('='))) {
            event.preventDefault();
            const kept = variables.filter((variable, position) => position !== index && variable.key);
            onChange([...kept, ...parsed]);
        }
    };

    return (
        <div className="flex flex-col gap-3">
            {variables.map((variable, index) => {
                const keyError = errors[`${prefix}.${index}.key`];
                const valueError = errors[`${prefix}.${index}.value`];

                return (
                    <div key={index} className="grid gap-2 sm:grid-cols-[1fr_1.4fr_auto]">
                        <div>
                            <input
                                aria-label="Key"
                                className={`${input} font-mono`}
                                placeholder="EXAMPLE_KEY"
                                value={variable.key}
                                onChange={(event) => update(index, { key: event.target.value })}
                                onPaste={(event) => paste(index, event)}
                            />
                            {keyError && <p className="mt-1 text-xs text-cabai">{keyError}</p>}
                        </div>
                        <div>
                            <input
                                aria-label="Value"
                                className={`${input} font-mono`}
                                placeholder="value"
                                value={variable.value}
                                onChange={(event) => update(index, { value: event.target.value })}
                            />
                            {valueError && <p className="mt-1 text-xs text-cabai">{valueError}</p>}
                        </div>
                        <div className="flex items-center gap-3 text-xs text-ink-soft">
                            <label className="flex items-center gap-1">
                                <input
                                    type="checkbox"
                                    checked={variable.production}
                                    onChange={(event) => update(index, { production: event.target.checked })}
                                />
                                Production
                            </label>
                            <label className="flex items-center gap-1">
                                <input
                                    type="checkbox"
                                    checked={variable.preview}
                                    onChange={(event) => update(index, { preview: event.target.checked })}
                                />
                                Preview
                            </label>
                            <button
                                type="button"
                                aria-label={`Remove ${variable.key || 'row'}`}
                                className="rounded px-1.5 text-base text-ink-soft hover:text-cabai"
                                onClick={() => onChange(variables.filter((_, position) => position !== index))}
                            >
                                ×
                            </button>
                        </div>
                    </div>
                );
            })}
            <div className="flex flex-wrap items-center gap-3">
                <button
                    type="button"
                    className="text-sm font-medium text-nila hover:underline"
                    onClick={() => onChange([...variables, emptyVariable()])}
                >
                    Add variable
                </button>
                <span className="text-xs text-ink-soft">
                    Tip: paste a .env file into a key field to add many at once.
                </span>
            </div>
        </div>
    );
}
