import { ref, watchEffect } from "vue";

export type ThemeMode = "dark" | "light";

const STORAGE_KEY = "sessionmesh-website-theme";

function loadInitialTheme(): ThemeMode {
  if (typeof window === "undefined") return "dark";
  const saved = window.localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark") return saved;
  return "dark";
}

const theme = ref<ThemeMode>(loadInitialTheme());

export function useTheme() {
  watchEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.setAttribute("data-theme", theme.value);
    }
    if (typeof window !== "undefined") {
      window.localStorage.setItem(STORAGE_KEY, theme.value);
    }
  });

  function toggleTheme() {
    theme.value = theme.value === "dark" ? "light" : "dark";
  }

  return {
    theme,
    toggleTheme,
  };
}
