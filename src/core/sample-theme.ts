// The appearance for working on the interface in a browser. Loaded only by the dev server (see api.ts).
// The stylesheet is the first look, light or dark as the browser asks; choosing something in Settings
// shows there but does not restyle the page, since that is worked out in Rust. The file is written by a
// test in src-tauri/src/theme.rs.
import manifest from "../../theme-kit.json";
import type { AppearanceSettings, AppearanceState } from "../theme-kit/appearance";
import css from "./sample-theme.css?raw";

const first = {
  contrast: "standard",
  animations: "system",
  transparency: "system",
  density: "comfortable",
  font: "system",
  text_size: 100,
  zoom: 100,
  ...manifest.defaults,
};
let settings = { ...first, mode: "system" } as AppearanceSettings;

function state(): AppearanceState {
  const fields = settings.field_corners === "linked" ? settings.radius : settings.field_corners;
  const edges = settings.field_border === "linked" ? settings.panel_border : settings.field_border;
  return {
    settings,
    effective: {
      radius: settings.radius,
      field_corners: fields,
      button_corners: settings.button_corners === "linked" ? fields : settings.button_corners,
      panel_border: settings.panel_border,
      field_border: edges,
      button_border: settings.button_border === "linked" ? edges : settings.button_border,
    },
    preset: null,
    synced: false,
    modified: false,
    presets: [],
    palette: [],
    transparency_available: true,
    zoom_available: manifest.zoom,
    warnings: [],
    version: "sample",
    paths: { settings: "", presets: "" },
  };
}

export async function call(op: string, args?: Record<string, unknown>): Promise<unknown> {
  if (op === "css") return { css, version: "sample" };
  if (op === "patch") settings = { ...settings, ...(args?.settings as Partial<AppearanceSettings>) };
  return state();
}
