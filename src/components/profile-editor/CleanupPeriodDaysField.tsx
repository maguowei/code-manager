import { useEffect, useRef, useState } from "react";
import { useI18n } from "../../i18n";
import { EDITOR_CONTROL_SURFACE_CLASS } from "../editor-layout";
import { Input } from "../ui/input";

interface CleanupPeriodDaysFieldProps {
  id?: string;
  ariaLabel: string;
  /** 当前已写入配置的天数；null 表示未设置（沿用 Claude Code 默认 30 天） */
  value: number | null;
  placeholder?: string;
  min?: number;
  max?: number;
  /** 提交合法天数；空串提交 null 以删除该键 */
  onChange: (value: number | null) => void;
  /** 校验错误变化（空串表示通过），供上层聚合错误并阻断保存 */
  onValidationErrorChange?: (message: string) => void;
}

interface ParsedDraft {
  valid: boolean;
  value: number | null;
}

/**
 * 把输入草稿解析为天数：空串表示清除该键；仅接受 min–max 范围内的整数。
 * 用文本输入 + 手写解析而不是 type="number"，避免浏览器把非法输入静默当成空串。
 */
function parseDraft(raw: string, min: number, max?: number): ParsedDraft {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return { valid: true, value: null };
  }
  if (!/^\d+$/.test(trimmed)) {
    return { valid: false, value: null };
  }
  const parsed = Number(trimmed);
  if (!Number.isSafeInteger(parsed) || parsed < min || (max !== undefined && parsed > max)) {
    return { valid: false, value: null };
  }
  return { valid: true, value: parsed };
}

/**
 * cleanupPeriodDays 数值字段：内部维护输入草稿，合法值实时写回配置，
 * 非法草稿只展示内联错误、不写回（settings 中保持上一次合法值）。
 */
function CleanupPeriodDaysField({
  id,
  ariaLabel,
  value,
  placeholder,
  min = 1,
  max,
  onChange,
  onValidationErrorChange,
}: CleanupPeriodDaysFieldProps) {
  const { t } = useI18n();
  const [draft, setDraft] = useState(() => (value === null ? "" : String(value)));
  const lastEmittedRef = useRef<number | null>(value);
  const errorCallbackRef = useRef(onValidationErrorChange);
  errorCallbackRef.current = onValidationErrorChange;

  // 外部值变化（切换配置、JSON 面板修改）时同步草稿；自己触发的回写不覆盖用户输入
  useEffect(() => {
    if (value === lastEmittedRef.current) {
      return;
    }
    lastEmittedRef.current = value;
    setDraft(value === null ? "" : String(value));
  }, [value]);

  const parsed = parseDraft(draft, min, max);
  const errorMessage = parsed.valid
    ? ""
    : t("profiles.editor.cleanupPeriodDays.invalid").replace("{min}", String(min));

  // 只把校验错误上报一次，避免每次渲染都触发上层 setState
  useEffect(() => {
    errorCallbackRef.current?.(errorMessage);
  }, [errorMessage]);

  // 组件卸载时清除错误，防止残留错误长期阻断保存
  useEffect(() => () => errorCallbackRef.current?.(""), []);

  function handleChange(raw: string) {
    setDraft(raw);
    const next = parseDraft(raw, min, max);
    if (!next.valid) {
      return;
    }
    if (next.value !== value) {
      lastEmittedRef.current = next.value;
      onChange(next.value);
    }
  }

  const describedBy = errorMessage ? `${id}-error` : undefined;

  return (
    <div className="grid gap-2">
      <Input
        id={id}
        type="text"
        inputMode="numeric"
        pattern="[0-9]*"
        className={EDITOR_CONTROL_SURFACE_CLASS}
        value={draft}
        placeholder={placeholder}
        aria-label={ariaLabel}
        aria-invalid={errorMessage ? true : undefined}
        aria-describedby={describedBy}
        onChange={(event) => handleChange(event.target.value)}
      />
      {errorMessage ? (
        <p id={`${id}-error`} role="alert" className="m-0 text-xs font-medium text-destructive">
          {errorMessage}
        </p>
      ) : null}
    </div>
  );
}

export default CleanupPeriodDaysField;
