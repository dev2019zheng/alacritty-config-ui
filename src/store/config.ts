import { create } from "zustand";
import * as api from "../lib/commands";
import type { ConfigStateDto, EditorConfig, ThemeEntryDto } from "../types/config";
import type { FontFamilyInfo, RuntimeInfo } from "../ui/contracts";

interface ConfigStore {
  config: ConfigStateDto | null;
  savedConfig?: EditorConfig;
  themes: ThemeEntryDto[];
  fonts: FontFamilyInfo[];
  themeDiagnostics:string[];
  runtime: RuntimeInfo | null;
  loading: boolean;
  saving: boolean;
  error: string | null;
  status: string | null;
  hasSaved: boolean;
  lastSavedAt: string | null;
  bootstrap: () => Promise<boolean>;
  loadConfig: (path: string) => Promise<boolean>;
  createConfig: (path: string) => Promise<boolean>;
  reload: () => Promise<boolean>;
  save: () => Promise<boolean>;
  patchConfig: (mutate: (draft: EditorConfig) => void) => void;
  applyTheme: (entry: ThemeEntryDto, customName?: string) => Promise<boolean>;
  setBase: (path: string) => Promise<boolean>;
  setTheme: (path: string) => Promise<boolean>;
  copyUser: (path: string) => Promise<boolean>;
  restoreBackup: (path: string) => Promise<boolean>;
  detectRuntime: (path?: string) => Promise<void>;
  setError: (message: string | null) => void;
}

const message = (error: unknown) => error instanceof Error ? error.message : String(error);
let pendingPatch = false;
let bootstrapped = false;
export const useConfigStore = create<ConfigStore>()((set, get) => {
  // Native operations are serialized; local edits are applied atomically to the
  // native draft before a stage/save, avoiding out-of-order slider responses.
  let tail: Promise<unknown> = Promise.resolve();
  let persisted: ConfigStateDto | null = null;
  const enqueue = <T,>(operation: () => Promise<T>): Promise<T> => {
    const result = tail.then(operation, operation);
    tail = result.catch(() => undefined);
    return result;
  };
  const flush = async () => {
    if (!pendingPatch) return;
    pendingPatch = false;
    const current = get().config;
    if (current) {
      const snapshot = structuredClone(current.merged);
      try { await enqueue(() => api.updateConfig(snapshot)); }
      catch (error) {
        pendingPatch = true;
        set({error: message(error)});
        throw error;
      }
    }
  };
  const refresh = async () => {
    try { const [themes,themeDiagnostics]=await Promise.all([api.listThemes(),api.listThemeDiagnostics()]);set({themes,themeDiagnostics}); }
    catch (error) { set({error: message(error)}); }
  };
  const load = async (fn: () => Promise<ConfigStateDto>, isBootstrap = false) => {
    if (get().loading || get().saving) return false;
    set({loading: true, error: null, status: null});
    const hadPendingPatch=pendingPatch;
    try {
      const config = await enqueue(fn);
      pendingPatch=false;
      persisted=structuredClone(config);
      set({config, savedConfig: structuredClone(config.merged), hasSaved: false,lastSavedAt:null});
      await refresh();
      return true;
    } catch (error) {
      pendingPatch=hadPendingPatch;
      set({error: message(error)});
      if (isBootstrap) set({config: null});
      return false;
    } finally {set({loading: false});}
  };
  const stage = async (fn: () => Promise<ConfigStateDto>) => {
    if (get().loading || get().saving) return false;
    set({saving: true, error: null, status: null});
    try {
      await flush();
      const config = await enqueue(fn);
      set({config});
      return true;
    } catch (error) {set({error: message(error)});return false;}
    finally {set({saving: false});}
  };
  return {
    config: null, themes: [], fonts: [], themeDiagnostics: [], runtime: null, loading: false, saving: false,
    error: null, status: null, hasSaved: false, lastSavedAt:null,
    async bootstrap() {
      if (bootstrapped) return !!get().config;
      bootstrapped = true;
      void get().detectRuntime();
      void api.listSystemFontFaces().then(fonts => set({fonts})).catch(error => set({error: message(error)}));
      return load(api.loadDefaultConfig, true);
    },
    loadConfig: path => load(() => api.loadConfig(path)),
    createConfig: path => load(() => api.createConfig(path)),
    reload: () => load(api.reloadConfig),
    async save() {
      if (!get().config?.dirty) return true;
      if (get().loading || get().saving) return false;
      set({saving: true, error: null, status: null});
      try {
        await flush();
        const config = await enqueue(api.saveConfig);
        if(!config.dirty)persisted=structuredClone(config);
        set({config, savedConfig: config.dirty?get().savedConfig:structuredClone(config.merged), hasSaved: !config.dirty, status: config.dirty ? null : "saved",lastSavedAt:config.dirty?get().lastSavedAt:new Date().toISOString()});
        await refresh();
        return !config.dirty;
      } catch (error) {set({error: message(error)});return false;}
      finally {set({saving: false});}
    },
    patchConfig(mutate) {
      const current = get().config;
      if (!current || current.readOnly || get().loading || get().saving) return;
      const merged = structuredClone(current.merged);
      mutate(merged);
      if (JSON.stringify(merged) === JSON.stringify(current.merged)) return;
      pendingPatch = true;
      const dirty=!persisted||persisted.dirty||["rootPath","basePath","activeThemePath"].some(key=>current[key as keyof ConfigStateDto]!==persisted![key as keyof ConfigStateDto])||JSON.stringify(merged)!==JSON.stringify(persisted.merged);
      set({config: {...current, merged, dirty}, status: null});
      // Keep edits in the visible draft until a native operation needs the latest state.
    },
    applyTheme: (entry, customName) => stage(() => api.applyThemeEntry(entry, customName)),
    setBase: path => stage(() => api.setBaseImport(path)),
    setTheme: path => stage(() => api.setThemeImport(path)),
    copyUser: path => stage(() => api.copyToUser(path)),
    restoreBackup: path => stage(() => api.restoreBackup(path)),
    async detectRuntime(path) {
      try {set({runtime: await api.detectRuntime(path)});}
      catch (error) {set({runtime: null, error: message(error)});}
    },
    setError: error => set({error}),
  };
});
