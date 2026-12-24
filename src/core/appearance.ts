// The window's appearance: its settings, presets and live stylesheet, from the shared library theme-kit.
import { createAppearance } from "../theme-kit/appearance";
import { themeBackend } from "./api";

export const appearance = createAppearance(themeBackend);
