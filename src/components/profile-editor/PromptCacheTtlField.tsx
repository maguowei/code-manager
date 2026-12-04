import { useState } from "react";
import { cn } from "@/lib/utils";
import { useI18n } from "../../i18n";
import { EDITOR_CONTROL_SURFACE_CLASS } from "../editor-layout";
import { TYPOGRAPHY } from "../typography-classes";
import { SegmentedControl } from "../ui/segmented-control";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../ui/select";
import BehaviorFieldHeader from "./BehaviorFieldHeader";
import FieldDocsLinkButton from "./FieldDocsLinkButton";
import FieldHelpButton from "./FieldHelpButton";
import { getFieldHelperKey, type SettingsFieldDefinition } from "./settings-form-registry";

const EMPTY_SELECT_VALUE = "__empty__";

type TtlMode = "unified" | "separate";

export interface PromptCacheTtlChange {
  main?: string;
  subagent?: string;
}

interface PromptCacheTtlFieldProps {
  idPrefix: string;
  mainField: SettingsFieldDefinition;
  subagentField: SettingsFieldDefinition;
  /** 主对话当前生效值（env 覆盖 -> 供应商默认 -> 顶层同义键） */
  mainValue: string;
  /** Subagent 当前生效值 */
  subagentValue: string;
  docsHref: string;
  /** 一次性写回一个或两个桶，避免统一模式下两次写回 */
  onChange: (change: PromptCacheTtlChange) => void;
}

// Prompt Cache TTL：主对话与 Subagent 两个请求桶，支持「统一」一次设置两者或「分别」独立设置
function PromptCacheTtlField({
  idPrefix,
  mainField,
  subagentField,
  mainValue,
  subagentValue,
  docsHref,
  onChange,
}: PromptCacheTtlFieldProps) {
  const { language, t } = useI18n();
  // 打开编辑器时两值相同（含都未设置）默认统一，否则分别
  const [preferredMode, setPreferredMode] = useState<TtlMode>(() =>
    mainValue === subagentValue ? "unified" : "separate",
  );
  // 两值被外部改动拉开（如 JSON 编辑）时强制按分别展示，避免统一下拉藏掉 Subagent 的不同取值
  const mode: TtlMode =
    preferredMode === "unified" && mainValue !== subagentValue ? "separate" : preferredMode;
  const groupLabel = t("profileEditor.promptCacheTtl.label");
  const unifiedId = `${idPrefix}-field-promptCacheTtl-unified`;
  const customLabel = (value: string) =>
    t("profileEditor.promptCacheTtl.customValue").replace("{value}", value);

  function handleModeChange(next: TtlMode) {
    setPreferredMode(next);
    // 分别 -> 统一会写配置：以主对话值为准覆盖 Subagent；两值已一致时不做 no-op 写回。
    // 统一 -> 分别只切换展示，不写配置
    if (next === "unified" && mainValue !== subagentValue) {
      onChange({ main: mainValue, subagent: mainValue });
    }
  }

  function renderSelect(
    id: string,
    field: SettingsFieldDefinition,
    value: string,
    onValueChange: (value: string) => void,
  ) {
    const options = field.options ?? [];
    const resolvedOptions =
      value && !options.some((option) => option.value === value)
        ? [...options, { value, label: { zh: customLabel(value), en: customLabel(value) } }]
        : options;
    return (
      <Select
        value={value || EMPTY_SELECT_VALUE}
        onValueChange={(next) => onValueChange(next === EMPTY_SELECT_VALUE ? "" : next)}
      >
        <SelectTrigger id={id} className={cn("w-full", EDITOR_CONTROL_SURFACE_CLASS)}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {resolvedOptions.map((option) => (
              <SelectItem
                key={option.value || EMPTY_SELECT_VALUE}
                value={option.value || EMPTY_SELECT_VALUE}
              >
                {option.label[language]}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
    );
  }

  return (
    <div className="grid gap-2" data-slot="prompt-cache-ttl-field">
      <div className="flex flex-wrap items-center gap-2">
        {mode === "unified" ? (
          <label htmlFor={unifiedId} className="text-sm font-medium">
            {groupLabel}
          </label>
        ) : (
          <span className="text-sm font-medium">{groupLabel}</span>
        )}
        {/* 分别模式下每个字段自带帮助按钮，组级帮助只在统一模式显示 */}
        {mode === "unified" ? (
          <FieldHelpButton
            helperKey={`${getFieldHelperKey(mainField)} / ${getFieldHelperKey(subagentField)}`}
          />
        ) : null}
        <FieldDocsLinkButton
          href={docsHref}
          ariaLabel={t("profileEditor.docs.openFieldAriaLabel").replace("{label}", groupLabel)}
        />
        <SegmentedControl<TtlMode>
          className="ml-auto"
          ariaLabel={t("profileEditor.promptCacheTtl.modeAriaLabel")}
          value={mode}
          onValueChange={handleModeChange}
          items={[
            { value: "unified", label: t("profileEditor.promptCacheTtl.modeUnified") },
            { value: "separate", label: t("profileEditor.promptCacheTtl.modeSeparate") },
          ]}
        />
      </div>
      {mode === "unified" ? (
        <div className="grid gap-4 md:grid-cols-2">
          {renderSelect(unifiedId, mainField, mainValue, (value) =>
            onChange({ main: value, subagent: value }),
          )}
        </div>
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {[
            { field: mainField, value: mainValue, bucket: "main" as const },
            { field: subagentField, value: subagentValue, bucket: "subagent" as const },
          ].map(({ field, value, bucket }) => {
            const id = `${idPrefix}-field-${field.key}`;
            return (
              <div key={field.key} className="grid gap-2" data-slot="settings-field">
                <BehaviorFieldHeader
                  label={field.label[language]}
                  inputId={id}
                  helperKey={getFieldHelperKey(field)}
                />
                {renderSelect(id, field, value, (next) => onChange({ [bucket]: next }))}
              </div>
            );
          })}
        </div>
      )}
      <p className={TYPOGRAPHY.auxiliary}>{t("profileEditor.promptCacheTtl.hint")}</p>
    </div>
  );
}

export default PromptCacheTtlField;
