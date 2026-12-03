import { computed, ref, watch } from "vue";
import { resolveTheme } from "../lib/theme";
import { translate, translateFormat, type MessageKey } from "../lib/i18n";
import type { FontOption, Language, Theme } from "../types";

/**
 * Language, theme, fonts, and panel visibility. The refs stay here because the
 * settings snapshot, the editor, and the shell all read them; this composable
 * owns their persisted defaults and the DOM side effects.
 */
export function useAppearance() {
  const language = ref<Language>(
    (localStorage.getItem("nodlith.language") as Language) || "ar",
  );
  const theme = ref<Theme>(
    (localStorage.getItem("nodlith.theme") as Theme) || "dark",
  );
  const systemDark = ref(false);
  const effectiveTheme = computed(() =>
    resolveTheme(theme.value, systemDark.value),
  );
  let systemThemeQuery: MediaQueryList | null = null;
  const dir = computed(() => (language.value === "ar" ? "rtl" : "ltr"));
  const t = (key: MessageKey) => translate(language.value, key);
  const tFormat = (key: MessageKey, values: Record<string, string | number>) =>
    translateFormat(language.value, key, values);

  const latinFontOptions: FontOption[] = [
    { id: "inter", label: "Inter", stack: '"Inter"' },
    { id: "ibm-plex-sans", label: "IBM Plex Sans", stack: '"IBM Plex Sans"' },
    { id: "source-sans-3", label: "Source Sans 3", stack: '"Source Sans 3"' },
    { id: "public-sans", label: "Public Sans", stack: '"Public Sans"' },
    { id: "lora", label: "Lora (serif)", stack: '"Lora"' },
    {
      id: "system",
      label: "System UI",
      stack: 'system-ui, -apple-system, "Segoe UI"',
    },
  ];

  const arabicFontOptions: FontOption[] = [
    {
      id: "ibm-plex-arabic",
      label: "IBM Plex Sans Arabic",
      stack: '"IBM Plex Sans Arabic"',
    },
    {
      id: "noto-sans-arabic",
      label: "Noto Sans Arabic",
      stack: '"Noto Sans Arabic"',
    },
    { id: "cairo", label: "Cairo", stack: '"Cairo"' },
    { id: "tajawal", label: "Tajawal", stack: '"Tajawal"' },
    { id: "vazirmatn", label: "Vazirmatn", stack: '"Vazirmatn"' },
    { id: "amiri", label: "Amiri (serif)", stack: '"Amiri"' },
    {
      id: "system-arabic",
      label: "System Arabic",
      stack: '"Noto Naskh Arabic", "Segoe UI", Tahoma',
    },
  ];

  function fontStack(options: FontOption[], id: string): string {
    return (options.find((option) => option.id === id) ?? options[0]).stack;
  }

  const latinFontId = ref(localStorage.getItem("nodlith.fontLatin") || "inter");
  const arabicFontId = ref(
    localStorage.getItem("nodlith.fontArabic") || "cairo",
  );
  const latinStack = computed(() =>
    fontStack(latinFontOptions, latinFontId.value),
  );
  const arabicStack = computed(() =>
    fontStack(arabicFontOptions, arabicFontId.value),
  );

  const sidebarOpen = ref(
    localStorage.getItem("nodlith.sidebarOpen") !== "false",
  );
  const inspectorOpen = ref(
    localStorage.getItem("nodlith.inspectorOpen") !== "false",
  );
  const sidebarWidth = ref(
    Number(localStorage.getItem("nodlith.sidebarWidth")) || 260,
  );
  const inspectorWidth = ref(
    Number(localStorage.getItem("nodlith.inspectorWidth")) || 280,
  );

  function toggleLanguage() {
    language.value = language.value === "ar" ? "en" : "ar";
  }

  function toggleTheme() {
    theme.value = effectiveTheme.value === "dark" ? "light" : "dark";
  }

  function onSystemThemeChange(event: MediaQueryListEvent) {
    systemDark.value = event.matches;
  }

  function attachAppearance() {
    systemThemeQuery = window.matchMedia("(prefers-color-scheme: dark)");
    systemDark.value = systemThemeQuery.matches;
    systemThemeQuery.addEventListener("change", onSystemThemeChange);
  }

  function detachAppearance() {
    systemThemeQuery?.removeEventListener("change", onSystemThemeChange);
    systemThemeQuery = null;
  }

  watch(
    language,
    (value) => {
      localStorage.setItem("nodlith.language", value);
      document.documentElement.lang = value;
      document.documentElement.dir = value === "ar" ? "rtl" : "ltr";
    },
    { immediate: true },
  );

  watch(theme, (value) => {
    localStorage.setItem("nodlith.theme", value);
  });

  watch(
    effectiveTheme,
    (value) => {
      document.documentElement.dataset.theme = value;
    },
    { immediate: true },
  );

  watch([sidebarOpen, inspectorOpen], () => {
    localStorage.setItem("nodlith.sidebarOpen", String(sidebarOpen.value));
    localStorage.setItem(
      "nodlith.inspectorOpen",
      String(inspectorOpen.value),
    );
  });

  watch(
    [latinStack, arabicStack],
    ([latin, arabic]) => {
      const root = document.documentElement;
      root.style.setProperty("--font-latin", latin);
      root.style.setProperty("--font-arabic", arabic);
    },
    { immediate: true },
  );

  watch(latinFontId, (value) => {
    localStorage.setItem("nodlith.fontLatin", value);
  });

  watch(arabicFontId, (value) => {
    localStorage.setItem("nodlith.fontArabic", value);
  });

  return {
    language,
    theme,
    effectiveTheme,
    dir,
    t,
    tFormat,
    latinFontOptions,
    arabicFontOptions,
    latinFontId,
    arabicFontId,
    latinStack,
    arabicStack,
    sidebarOpen,
    inspectorOpen,
    sidebarWidth,
    inspectorWidth,
    toggleLanguage,
    toggleTheme,
    attachAppearance,
    detachAppearance,
  };
}
