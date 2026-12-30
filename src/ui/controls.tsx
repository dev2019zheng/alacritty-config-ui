import { useId, useState, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes } from "react";

type Tone = "info" | "error" | "warning" | "success";
type ButtonVariant = "default" | "outline" | "primary";
export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
}
export function Button({ variant = "default", className, type = "button", ...props }: ButtonProps) {
  return <button type={type} className={[variant !== "default" ? variant : "", className].filter(Boolean).join(" ")} {...props} />;
}

export function PageHeader({ title, description, children }: { title: ReactNode; description?: ReactNode; children?: ReactNode }) {
  return <header className="pagehead"><div><h1>{title}</h1>{description && <p>{description}</p>}</div>{children}</header>;
}

export function Section({ title, children, className = "" }: { title?: ReactNode; children: ReactNode; className?: string }) {
  return <section className={`section ${className}`}>{title && <h2>{title}</h2>}{children}</section>;
}

export function SettingRow({ label, hint, children, htmlFor }: { label: ReactNode; hint?: ReactNode; children: ReactNode; htmlFor?: string }) {
  return <div className="row">
    <div>{htmlFor ? <label htmlFor={htmlFor}>{label}</label> : <span className="row-label">{label}</span>}
      {hint && <div className="row-hint">{hint}</div>}</div>
    <div className="control">{children}</div>
  </div>;
}

export function AdvancedSection({ title, children }: { title: ReactNode; children: ReactNode }) {
  return <details className="advanced"><summary>{title}</summary><div className="advanced-body">{children}</div></details>;
}

export function Toggle({ checked, onChange, label, disabled, id }: { checked: boolean; onChange: (value: boolean) => void; label: string; disabled?: boolean; id?: string }) {
  return <span className="switch-wrap"><button type="button" className="switch" id={id} role="switch" aria-label={label} aria-checked={checked} disabled={disabled} onClick={() => onChange(!checked)} /></span>;
}

interface NumberInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "onInvalid" | "type" | "value" | "min" | "max" | "step"> {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  onChange: (value: number) => void;
  onInvalid?: (invalid: boolean) => void;
  invalidText?: string;
}
/** Only valid edits reach the draft. Preserve partial input while typing. */
export function NumberInput({ value, min, max, step = 1, unit, onChange, onInvalid, invalidText, onBlur, onFocus, ...props }: NumberInputProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [error, setError] = useState(false);
  const invalidId = useId();
  const valid = (text: string) => {
    const n = Number(text);
    return text.trim() !== "" && Number.isFinite(n) && (min === undefined || n >= min) && (max === undefined || n <= max)
      && (step === undefined || Math.abs((n - (min ?? 0)) / step - Math.round((n - (min ?? 0)) / step)) < 1e-7);
  };
  return <span className="control-number">
    <input {...props} type="number" value={editing ?? value} min={min} max={max} step={step} aria-invalid={error || undefined}
      aria-describedby={error && invalidText ? invalidId : props["aria-describedby"]}
      onFocus={e => { setEditing(String(value)); onFocus?.(e); }}
      onChange={e => {
        const text = e.currentTarget.value;
        setEditing(text);
        const okay = valid(text);
        setError(!okay); onInvalid?.(!okay);
        if (okay) onChange(Number(text));
      }}
      onBlur={e => {
        // A malformed field stays visible and blocks Save until corrected.
        if (valid(e.currentTarget.value)) { setEditing(null); setError(false); onInvalid?.(false); }
        onBlur?.(e);
      }} />
    {unit && <span className="unit">{unit}</span>}
    {error && invalidText && <small id={invalidId} className="error" role="alert">{invalidText}</small>}
  </span>;
}

interface RangeInputProps extends NumberInputProps { min: number; max: number; label: string }
export function RangeInput({ label, min, max, step = 1, value, onChange, disabled, ...rest }: RangeInputProps) {
  return <span className="control-range">
    <input type="range" aria-label={label} min={min} max={max} step={step} value={value} disabled={disabled} onChange={e => onChange(e.currentTarget.valueAsNumber)} />
    <NumberInput {...rest} aria-label={rest["aria-label"] ?? label} min={min} max={max} step={step} value={value} onChange={onChange} disabled={disabled} />
  </span>;
}

export function SelectInput({ options, value, onChange, ...props }: Omit<SelectHTMLAttributes<HTMLSelectElement>, "value" | "onChange"> & { options: readonly { value: string; label: ReactNode; disabled?: boolean }[]; value: string; onChange: (value: string) => void; }) {
  return <select {...props} value={value} onChange={e => onChange(e.currentTarget.value)}>
    {options.map(o => <option key={o.value} value={o.value} disabled={o.disabled}>{o.label}</option>)}
  </select>;
}

export function Notice({ tone = "info", children }: { tone?: Tone; children: ReactNode }) {
  return <div className="notice" data-tone={tone} role={tone === "error" ? "alert" : "status"}>{children}</div>;
}
