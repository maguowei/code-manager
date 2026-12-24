import { describe, expect, it } from "vitest";
import type { Provider } from "../../types";
import {
  applyEnvDefaults,
  applyProviderAutofill,
  formatModelTestDurationMs,
  getEnabledPluginsSummary,
  prettyJson,
  providerDisplayName,
  providerNameById,
  providerSlugFromId,
  readEnvString,
  readMappedString,
  readScopedSettingsWithEnv,
  readTopLevelNumber,
  replaceScopedSettingsWithEnv,
  resolveProfileEffectiveEffort,
  resolveProfileEffectiveModel,
  resolveProviderAutofillValues,
  setEnvString,
  setMappedString,
  setTopLevelBoolean,
  setTopLevelNumber,
  setTopLevelObject,
  setTopLevelString,
  truncateModelTestErrorMessage,
} from "../config-workspace-utils";

/** 段 B：Provider 默认模型完全来自 env 显式声明，不再按模型 category 隐式推断 */
const PRESETS: Provider[] = [
  {
    id: "builtin:openrouter",
    name: "OpenRouter",
    description: "OpenRouter 供应商",
    localizedName: {
      zh: "开放路由",
      en: "OpenRouter",
    },
    models: [{ id: "claude-opus-4-1" }, { id: "claude-sonnet-4-6" }, { id: "claude-haiku-4-5" }],
    modelSuggestions: ["claude-sonnet-4-6", "claude-opus-4-1"],
    env: {
      ANTHROPIC_BASE_URL: "https://openrouter.ai/api",
    },
  },
  {
    id: "custom:env-model",
    name: "Env Model",
    description: "环境变量模型供应商",
    localizedName: {
      zh: "环境变量模型",
      en: "Env Model",
    },
    modelSuggestions: ["claude-sonnet-4-6"],
    env: {
      ANTHROPIC_BASE_URL: "https://custom.api.com",
      ANTHROPIC_MODEL: "claude-env-override",
      ANTHROPIC_DEFAULT_HAIKU_MODEL: "haiku-env-override",
      CLAUDE_CODE_SUBAGENT_MODEL: "subagent-env-override",
    },
  },
  {
    id: "custom:suggestions-only",
    name: "Suggestions Only",
    description: "仅建议模型供应商",
    localizedName: {
      zh: "仅建议模型",
      en: "Suggestions Only",
    },
    modelSuggestions: ["claude-suggestion-only"],
    env: {},
  },
  {
    id: "custom:models-no-env",
    name: "Models Without Env",
    description: "仅有 models 但无 env 默认的供应商",
    localizedName: {
      zh: "无 env 模型",
      en: "Models Without Env",
    },
    models: [{ id: "claude-sonnet-only" }],
    modelSuggestions: [],
    env: {},
  },
  {
    id: "builtin:deepseek",
    name: "DeepSeek",
    description: "DeepSeek 供应商",
    localizedName: {
      zh: "DeepSeek",
      en: "DeepSeek",
    },
    models: [{ id: "deepseek-flash[1m]" }],
    modelSuggestions: ["deepseek-flash[1m]"],
    env: {
      ANTHROPIC_BASE_URL: "https://api.deepseek.com/anthropic",
      ANTHROPIC_MODEL: "deepseek-flash[1m]",
      ANTHROPIC_DEFAULT_OPUS_MODEL: "deepseek-flash[1m]",
      ANTHROPIC_DEFAULT_SONNET_MODEL: "deepseek-flash[1m]",
      ANTHROPIC_DEFAULT_HAIKU_MODEL: "deepseek-flash",
      CLAUDE_CODE_SUBAGENT_MODEL: "deepseek-flash",
      CLAUDE_CODE_EFFORT_LEVEL: "max",
    },
  },
];

describe("config-workspace-utils preset autofill", () => {
  it("counts enabled and total plugins with legacy truthy compatibility", () => {
    expect(
      getEnabledPluginsSummary({
        "formatter@anthropic-tools": true,
        "reviewer@anthropic-tools": false,
      }),
    ).toEqual({
      enabledCount: 1,
      totalCount: 2,
    });

    expect(
      getEnabledPluginsSummary({
        "docs@anthropic-tools": ["search"],
        "reviewer@anthropic-tools": false,
      }),
    ).toEqual({
      enabledCount: 1,
      totalCount: 2,
    });

    expect(getEnabledPluginsSummary({})).toEqual({
      enabledCount: 0,
      totalCount: 0,
    });

    expect(getEnabledPluginsSummary(null)).toEqual({
      enabledCount: 0,
      totalCount: 0,
    });
  });

  it("ignores provider models without explicit env (no implicit category matching)", () => {
    // openrouter 有 models 列表但 env 未声明默认模型：模型字段一律为空，不再隐式推断
    expect(resolveProviderAutofillValues(PRESETS, "builtin:openrouter")).toEqual({
      resolvedBaseUrl: "https://openrouter.ai/api",
      resolvedModel: undefined,
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined,
      resolvedHaikuModel: undefined,
      resolvedSubagentModel: undefined,
      resolvedEffortLevel: undefined,
    });
  });

  it("reads explicit env model overrides without falling back across levels", () => {
    expect(resolveProviderAutofillValues(PRESETS, "custom:env-model")).toEqual({
      resolvedBaseUrl: "https://custom.api.com",
      resolvedModel: "claude-env-override",
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined, // 不再回退到 resolvedModel
      resolvedHaikuModel: "haiku-env-override",
      resolvedSubagentModel: "subagent-env-override",
      resolvedEffortLevel: undefined,
    });
  });

  it("does not fall back to model suggestions when env is empty", () => {
    expect(resolveProviderAutofillValues(PRESETS, "custom:suggestions-only")).toEqual({
      resolvedBaseUrl: undefined,
      resolvedModel: undefined,
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined,
      resolvedHaikuModel: undefined,
      resolvedSubagentModel: undefined,
      resolvedEffortLevel: undefined,
    });
  });

  it("ignores models catalog when env declares no defaults", () => {
    expect(resolveProviderAutofillValues(PRESETS, "custom:models-no-env")).toEqual({
      resolvedBaseUrl: undefined,
      resolvedModel: undefined,
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined,
      resolvedHaikuModel: undefined,
      resolvedSubagentModel: undefined,
      resolvedEffortLevel: undefined,
    });
  });

  it("resolves DeepSeek official model/subagent/effort env defaults from provider env", () => {
    expect(resolveProviderAutofillValues(PRESETS, "builtin:deepseek")).toEqual({
      resolvedBaseUrl: "https://api.deepseek.com/anthropic",
      resolvedModel: "deepseek-flash[1m]",
      resolvedOpusModel: "deepseek-flash[1m]",
      resolvedSonnetModel: "deepseek-flash[1m]",
      resolvedHaikuModel: "deepseek-flash",
      resolvedSubagentModel: "deepseek-flash",
      resolvedEffortLevel: "max",
    });
  });

  it("returns empty autofill values when providerId is undefined", () => {
    expect(resolveProviderAutofillValues(PRESETS, undefined)).toEqual({});
  });

  it("keeps user model overrides untouched and only clears base url when switching to a resolvable provider", () => {
    const seededSettings = {
      env: {
        ANTHROPIC_AUTH_TOKEN: "token",
        ANTHROPIC_BASE_URL: "https://manual.example.com",
        ANTHROPIC_MODEL: "manual-model",
        ANTHROPIC_DEFAULT_OPUS_MODEL: "manual-opus",
        ANTHROPIC_DEFAULT_SONNET_MODEL: "manual-sonnet",
        ANTHROPIC_DEFAULT_HAIKU_MODEL: "manual-haiku",
        CLAUDE_CODE_SUBAGENT_MODEL: "manual-subagent",
        CLAUDE_CODE_EFFORT_LEVEL: "manual-effort",
        OTHER_ENV: "keep-me",
      },
      permissions: {
        defaultMode: "plan",
      },
    };

    // 覆盖层只存差异:不再覆盖用户已填的模型/effort,仅清掉残留地址(Provider 是地址单一事实源)
    expect(applyProviderAutofill(seededSettings, PRESETS, "builtin:deepseek")).toEqual({
      env: {
        ANTHROPIC_AUTH_TOKEN: "token",
        ANTHROPIC_MODEL: "manual-model",
        ANTHROPIC_DEFAULT_OPUS_MODEL: "manual-opus",
        ANTHROPIC_DEFAULT_SONNET_MODEL: "manual-sonnet",
        ANTHROPIC_DEFAULT_HAIKU_MODEL: "manual-haiku",
        CLAUDE_CODE_SUBAGENT_MODEL: "manual-subagent",
        CLAUDE_CODE_EFFORT_LEVEL: "manual-effort",
        OTHER_ENV: "keep-me",
      },
      permissions: {
        defaultMode: "plan",
      },
    });

    // 无可解析 provider 时不动任何字段(含地址)
    expect(applyProviderAutofill(seededSettings, PRESETS, undefined)).toEqual(seededSettings);
  });

  it("切到 opencode-go 时清掉残留的 ANTHROPIC_AUTH_TOKEN(避免 Bearer 优先遮蔽 API Key)", () => {
    const opencodeGoProviders: Provider[] = [
      {
        id: "builtin:opencode-go",
        name: "OpenCode Go",
        description: "OpenCode Go 供应商",
        localizedName: { zh: "OpenCode Go", en: "OpenCode Go" },
        models: [],
        modelSuggestions: [],
        env: { ANTHROPIC_BASE_URL: "https://opencode.ai/zen/go" },
      },
    ];
    const staleSettings = {
      env: {
        ANTHROPIC_AUTH_TOKEN: "stale-token",
        OTHER_ENV: "keep-me",
      },
    };

    // 切到 opencode-go:地址与旧认证 token 一并清空,无关 env 保留
    expect(
      applyProviderAutofill(staleSettings, opencodeGoProviders, "builtin:opencode-go"),
    ).toEqual({ env: { OTHER_ENV: "keep-me" } });
  });

  it("从 opencode-go 切走时保留 ANTHROPIC_API_KEY(x-api-key 为 Anthropic 兼容通用认证,不反向清理)", () => {
    const settings = {
      env: {
        ANTHROPIC_API_KEY: "sk-keep",
        ANTHROPIC_MODEL: "manual-model",
        OTHER_ENV: "keep-me",
      },
    };

    // 切到 deepseek(可解析)时只清地址,不清 API_KEY
    expect(applyProviderAutofill(settings, PRESETS, "builtin:deepseek")).toEqual({
      env: {
        ANTHROPIC_API_KEY: "sk-keep",
        ANTHROPIC_MODEL: "manual-model",
        OTHER_ENV: "keep-me",
      },
    });
  });
});

describe("config-workspace-utils profile effective summary", () => {
  it("uses provider env model/effort when profile does not override", () => {
    const profile = {
      providerId: "builtin:deepseek",
      settings: {
        env: {
          ANTHROPIC_AUTH_TOKEN: "token",
        },
      },
    };

    expect(resolveProfileEffectiveModel(profile, PRESETS)).toBe("deepseek-flash[1m]");
    expect(resolveProfileEffectiveEffort(profile, PRESETS)).toBe("max");
  });

  it("prefers profile overrides over provider defaults", () => {
    const profile = {
      providerId: "builtin:deepseek",
      settings: {
        env: {
          ANTHROPIC_MODEL: "profile-model",
          CLAUDE_CODE_EFFORT_LEVEL: "high",
        },
      },
    };

    expect(resolveProfileEffectiveModel(profile, PRESETS)).toBe("profile-model");
    expect(resolveProfileEffectiveEffort(profile, PRESETS)).toBe("high");
  });

  it("falls back to top-level model/effortLevel when env is empty", () => {
    const profile = {
      providerId: "builtin:openrouter",
      settings: {
        model: "top-level-model",
        effortLevel: "medium",
      },
    };

    expect(resolveProfileEffectiveModel(profile, PRESETS)).toBe("top-level-model");
    expect(resolveProfileEffectiveEffort(profile, PRESETS)).toBe("medium");
  });

  it("formats model test durations with ms under 1s and short seconds otherwise", () => {
    expect(formatModelTestDurationMs(119)).toBe("119ms");
    expect(formatModelTestDurationMs(999)).toBe("999ms");
    expect(formatModelTestDurationMs(1000)).toBe("1s");
    expect(formatModelTestDurationMs(3000)).toBe("3s");
    expect(formatModelTestDurationMs(3512)).toBe("3.5s");
    expect(formatModelTestDurationMs(-1)).toBe("0ms");
  });

  it("truncates long model test error messages for tooltips", () => {
    expect(truncateModelTestErrorMessage("short")).toBe("short");
    expect(truncateModelTestErrorMessage("a".repeat(130))).toBe(`${"a".repeat(119)}…`);
  });
});

describe("config-workspace-utils settings mutators", () => {
  it("serializes nullish values to an empty object literal", () => {
    expect(prettyJson(undefined)).toBe("{}");
    expect(prettyJson({ a: 1 })).toBe('{\n  "a": 1\n}');
  });

  it("sets or deletes a top-level string based on trimmed value", () => {
    expect(setTopLevelString({}, "name", "  hi  ")).toEqual({ name: "hi" });
    expect(setTopLevelString({ name: "old" }, "name", "   ")).toEqual({});
  });

  it("sets a top-level boolean only when enabled, deleting otherwise", () => {
    expect(setTopLevelBoolean({}, "flag", true)).toEqual({ flag: true });
    expect(setTopLevelBoolean({ flag: true }, "flag", false)).toEqual({});
  });

  it("sets a top-level number as JSON number and deletes on null", () => {
    expect(setTopLevelNumber({}, "cleanupPeriodDays", 30)).toEqual({ cleanupPeriodDays: 30 });
    expect(typeof setTopLevelNumber({}, "cleanupPeriodDays", 30).cleanupPeriodDays).toBe("number");
    expect(setTopLevelNumber({ cleanupPeriodDays: 30 }, "cleanupPeriodDays", null)).toEqual({});
    expect(setTopLevelNumber({ cleanupPeriodDays: 0 }, "cleanupPeriodDays", 1)).toEqual({
      cleanupPeriodDays: 1,
    });
  });

  it("reads a top-level number only when it is a finite number", () => {
    expect(readTopLevelNumber({ cleanupPeriodDays: 30 }, "cleanupPeriodDays")).toBe(30);
    expect(readTopLevelNumber({ cleanupPeriodDays: "30" }, "cleanupPeriodDays")).toBeNull();
    expect(readTopLevelNumber({}, "cleanupPeriodDays")).toBeNull();
    expect(readTopLevelNumber({ cleanupPeriodDays: Number.NaN }, "cleanupPeriodDays")).toBeNull();
  });

  it("stores a top-level object only when it has keys", () => {
    expect(setTopLevelObject({}, "env", { A: "1" })).toEqual({ env: { A: "1" } });
    expect(setTopLevelObject({ env: { A: "1" } }, "env", {})).toEqual({});
  });

  it("reads a string mapped to env first, then top-level, then empty", () => {
    expect(readMappedString({ env: { TOKEN: "from-env" } }, "token", "TOKEN")).toEqual({
      mappedToEnv: true,
      value: "from-env",
    });
    expect(readMappedString({ token: "from-top" }, "token", "TOKEN")).toEqual({
      mappedToEnv: false,
      value: "from-top",
    });
    expect(readMappedString({}, "token", "TOKEN")).toEqual({ mappedToEnv: false, value: "" });
    expect(readEnvString({ env: { TOKEN: "x" } }, "TOKEN")).toBe("x");
    expect(readEnvString({}, "TOKEN")).toBe("");
  });

  it("moves a mapped string between env and top-level and prunes empty env", () => {
    // 映射到 env：删除顶层键，写入 env
    expect(setMappedString({ token: "old" }, "token", "TOKEN", "v", true)).toEqual({
      env: { TOKEN: "v" },
    });
    // 映射到 env 但值为空：env 被清空后整体删除
    expect(setMappedString({ env: { TOKEN: "x" } }, "token", "TOKEN", "  ", true)).toEqual({});
    // 不映射：写入顶层键并删除 env 内残留
    expect(setMappedString({ env: { TOKEN: "x" } }, "token", "TOKEN", "v", false)).toEqual({
      token: "v",
    });
    // 不映射且值为空：删除顶层键
    expect(setMappedString({ token: "old" }, "token", "TOKEN", "", false)).toEqual({});
  });

  it("sets or removes an env string and prunes empty env", () => {
    expect(setEnvString({}, "TOKEN", "v")).toEqual({ env: { TOKEN: "v" } });
    expect(setEnvString({ env: { TOKEN: "x" } }, "TOKEN", "  ")).toEqual({});
  });

  it("applies env defaults only for missing keys", () => {
    expect(
      applyEnvDefaults({ env: { A: "kept" } }, [
        { envKey: "A", defaultValue: "ignored" },
        { envKey: "B", defaultValue: "added" },
      ]),
    ).toEqual({ env: { A: "kept", B: "added" } });
  });

  it("reads and replaces scoped settings together with their env keys", () => {
    const source = {
      permissions: { defaultMode: "plan" },
      hooks: { PreToolUse: [] },
      env: { SCOPED: "1", OTHER: "2" },
    };
    expect(readScopedSettingsWithEnv(source, ["permissions"], ["SCOPED"])).toEqual({
      permissions: { defaultMode: "plan" },
      env: { SCOPED: "1" },
    });

    // 替换：清掉旧 scoped/env 键，写入新值，env 清空后整体删除
    expect(
      replaceScopedSettingsWithEnv(
        { permissions: { defaultMode: "plan" }, env: { SCOPED: "1", KEEP: "2" } },
        ["permissions"],
        ["SCOPED"],
        { permissions: { defaultMode: "default" } },
      ),
    ).toEqual({ permissions: { defaultMode: "default" }, env: { KEEP: "2" } });

    expect(replaceScopedSettingsWithEnv({ env: { SCOPED: "1" } }, [], ["SCOPED"], {})).toEqual({});
  });

  it("derives a provider slug from the id segment after the colon", () => {
    expect(providerSlugFromId(undefined)).toBe("");
    expect(providerSlugFromId("  ")).toBe("");
    expect(providerSlugFromId("builtin:deepseek")).toBe("deepseek");
    expect(providerSlugFromId("plain")).toBe("plain");
  });

  it("resolves a provider display name by id with localized fallbacks", () => {
    expect(providerNameById(PRESETS, "builtin:deepseek", "zh")).toBe("DeepSeek");
    expect(providerNameById(PRESETS, "missing-id", "en")).toBe("missing-id");
    expect(providerNameById(PRESETS, undefined, "zh")).toBe("自定义");
    expect(providerNameById(PRESETS, undefined, "en")).toBe("Custom");
    expect(providerNameById(PRESETS, undefined, "zh", "未指定")).toBe("未指定");
  });

  it("picks the localized provider name per language", () => {
    const provider = PRESETS[0];
    expect(providerDisplayName(provider, "zh")).toBe("开放路由");
    expect(providerDisplayName(provider, "en")).toBe("OpenRouter");
  });

  it("ignores non-string and whitespace-only env values when resolving autofill", () => {
    const providers: Provider[] = [
      {
        id: "custom:dirty-env",
        name: "Dirty Env",
        description: "",
        localizedName: { zh: "脏 env", en: "Dirty Env" },
        modelSuggestions: [],
        env: {
          ANTHROPIC_MODEL: "   ",
          ANTHROPIC_BASE_URL: "https://ok.example.com",
        } as unknown as Record<string, string>,
      },
    ];
    expect(resolveProviderAutofillValues(providers, "custom:dirty-env")).toEqual({
      resolvedBaseUrl: "https://ok.example.com",
      resolvedModel: undefined,
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined,
      resolvedHaikuModel: undefined,
      resolvedSubagentModel: undefined,
      resolvedEffortLevel: undefined,
    });
    // provider 不存在时返回空对象
    expect(resolveProviderAutofillValues(providers, "missing")).toEqual({});
  });

  it("treats a provider without an env field as having no autofill values", () => {
    const providers = [
      {
        id: "custom:no-env",
        name: "No Env",
        description: "",
        localizedName: { zh: "无 env", en: "No Env" },
        modelSuggestions: [],
      },
    ] as unknown as Provider[];
    expect(resolveProviderAutofillValues(providers, "custom:no-env")).toEqual({
      resolvedBaseUrl: undefined,
      resolvedModel: undefined,
      resolvedOpusModel: undefined,
      resolvedSonnetModel: undefined,
      resolvedHaikuModel: undefined,
      resolvedSubagentModel: undefined,
      resolvedEffortLevel: undefined,
    });
  });
});
