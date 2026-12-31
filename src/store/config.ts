import { create } from "zustand";
import * as api from "../lib/commands";
import type { ConfigStateDto, EditorConfig, ThemeEntryDto } from "../types/config";
import type { FontFamilyInfo, RuntimeInfo } from "../ui/contracts";

interface ConfigStore {
  config: ConfigStateDto | null;
  savedConfig?: EditorConfig;
  // Presentation-only projection of input intents waiting for the native edit gate.
  queuedMerged?: EditorConfig;
  sessionKey:number;
  themes: ThemeEntryDto[];
  fonts: FontFamilyInfo[];
  themeDiagnostics:string[];
  runtime: RuntimeInfo | null;
  loading: boolean;
  saving: boolean;
  editing: boolean;
  error: string | null;
  status: string | null;
  hasSaved: boolean;
  lastSavedAt: string | null;
  bootstrap: (loader?: () => Promise<ConfigStateDto | null>) => Promise<boolean>;
  switchConfig: (loader: () => Promise<ConfigStateDto | null>) => Promise<boolean>;
  holdEditor: () => Promise<boolean>;
  releaseEditor: () => Promise<void>;
  flushDraft: () => Promise<boolean>;
  stageExternal: (fn: () => Promise<ConfigStateDto>) => Promise<boolean>;
  acceptNativeState: (config: ConfigStateDto) => boolean;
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
export function settingControlsBusy(state: Pick<ConfigStore,"loading"|"saving"|"editing">, page:string, autoSaving:boolean):boolean {
  // Gate acquisition must block actions that change roots or write files, not
  // focused setting inputs. The queue records subsequent keystrokes in order.
  return state.loading||state.saving||autoSaving||(state.editing&&(page==="config"||page==="themes"));
}
let pendingPatch = false;
let bootstrapped = false;
export const useConfigStore = create<ConfigStore>()((set, get) => {
  // Native operations are serialized; local edits are applied atomically to the
  // native draft before a stage/save, avoiding out-of-order slider responses.
  let tail: Promise<unknown> = Promise.resolve();
  let persisted: ConfigStateDto | null = null;
  // The native watcher must not write while an editor-only draft exists.
  // Acquire before the first mutation (not after a React render), serialize
  // acquisitions/releases, and hold it through failed saves.
  let editorHeld = false;
  let gateVerified=false;
  let activityTail: Promise<unknown> = Promise.resolve();
  const localEdits:Array<(draft:EditorConfig)=>void>=[];
  let localEditCount = 0;
  let generation = 0;
  const activity = <T,>(fn: () => Promise<T>): Promise<T> => {
    const result = activityTail.then(fn, fn);
    activityTail = result.catch(() => undefined);
    return result;
  };
  const holdEditor = async () => {
    try {
      await activity(async () => {
        if (api.isTauriRuntime && (!editorHeld||!gateVerified)) {
          const native=await api.setEditorActivity(true);
          editorHeld = true;
          gateVerified=false;
          const local=get().config;
          if(native && local && native.rootPath===local.rootPath){
            if(!pendingPatch&&!local.dirty){
              persisted=structuredClone(native);
              set({config:native,savedConfig:structuredClone(native.merged)});
            } else if (local.revision?.epoch!==native.revision?.epoch) {
              throw Error("Configuration changed before editing; reload before saving.");
            }
          } else if(native || local) {
            throw Error("Configuration target changed before editing; reload first.");
          }
          gateVerified=true;
        }
      });
      return true;
    } catch(error) { set({error:message(error)}); return false; }
  };
  const releaseEditor = async () => {
    try { await activity(async () => {
      if (localEditCount || get().config?.dirty || get().loading || get().saving) return;
      if (api.isTauriRuntime && editorHeld) {
        // Do not permit synchronous patches while a native release is in flight.
        editorHeld = false;
        gateVerified=false;
        try {
          if(pendingPatch)await flush();
          await api.setEditorActivity(false);
        } catch(error) {editorHeld=true;throw error;}
      }
    }); } catch(error) { set({error:message(error)}); }
  };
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
      const expectedGeneration=generation;
      try {
        const updated=await enqueue(() => api.updateConfig(snapshot));
        if(expectedGeneration===generation&&get().config?.rootPath===updated.rootPath)set({config:updated});
      }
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
  const load = async (fn: () => Promise<ConfigStateDto | null>, isBootstrap = false) => {
    if (get().loading || get().saving || get().editing) return false;
    set({loading: true, error: null, status: null});
    const hadPendingPatch=pendingPatch;
    try {
      const config = await enqueue(fn);
      pendingPatch=false;
      generation++;
      gateVerified=editorHeld;
      persisted=structuredClone(config);
      set({config, queuedMerged:undefined, sessionKey:generation, savedConfig: config ? structuredClone(config.merged) : undefined, hasSaved: false,lastSavedAt:null,
        ...(config ? {} : {themes:[],themeDiagnostics:[]})});
      if(config)await refresh();
      return true;
    } catch (error) {
      pendingPatch=hadPendingPatch;
      set({error: message(error)});
      if (isBootstrap) set({config: null});
      return false;
    } finally {set({loading: false});}
  };
  const stage = async (fn: () => Promise<ConfigStateDto>) => {
    if (get().loading || get().saving || get().editing) return false;
    set({saving: true, error: null, status: null});
    try {
      if(!await holdEditor())return false;
      await flush();
      const config = await enqueue(fn);
      set({config});
      return true;
    } catch (error) {set({error: message(error)});return false;}
    finally {set({saving: false});}
  };
  const commitLocalPatch = (mutate: (draft: EditorConfig) => void, expectedGeneration: number) => {
    const current = get().config;
    if (!current || current.readOnly || get().loading || get().saving || expectedGeneration!==generation) return;
    const merged = structuredClone(current.merged);
    mutate(merged);
    if (JSON.stringify(merged) === JSON.stringify(current.merged)) return;
    pendingPatch = true;
    const dirty=!persisted||persisted.dirty||["rootPath","basePath","activeThemePath"].some(key=>current[key as keyof ConfigStateDto]!==persisted![key as keyof ConfigStateDto])||JSON.stringify(merged)!==JSON.stringify(persisted.merged);
    set({config: {...current, merged, dirty}, status: null});
  };
  return {
    config: null, queuedMerged:undefined, sessionKey:0, themes: [], fonts: [], themeDiagnostics: [], runtime: null, loading: false, saving: false, editing: false,
    error: null, status: null, hasSaved: false, lastSavedAt:null,
    async bootstrap(loader) {
      if (bootstrapped) return !!get().config;
      bootstrapped = true;
      void get().detectRuntime();
      void api.listSystemFontFaces().then(fonts => set({fonts})).catch(error => set({error: message(error)}));
      return load(loader ?? api.loadDefaultConfig, true);
    },
    switchConfig: loader => load(loader),
    holdEditor, releaseEditor,
    async flushDraft() {
      if (get().loading || get().saving || get().editing) return false;
      set({saving:true});
      try { if(pendingPatch&&!await holdEditor())return false;await flush(); return true; } catch {return false;} finally {set({saving:false});}
    },
    stageExternal: stage,
    acceptNativeState(config) {
      const current=get().config;
      if(!current || current.rootPath!==config.rootPath || current.dirty || get().loading || get().saving || get().editing || pendingPatch) return false;
      if(config.revision&&current.revision&&/^\d+$/.test(config.revision.epoch)&&/^\d+$/.test(current.revision.epoch)&&BigInt(config.revision.epoch)<BigInt(current.revision.epoch))return false;
      persisted=structuredClone(config);
      set({config,savedConfig:structuredClone(config.merged)});
      void refresh();
      return true;
    },
    loadConfig: path => load(() => api.loadConfig(path)),
    createConfig: path => load(() => api.createConfig(path)),
    reload: () => load(api.reloadConfig),
    async save() {
      if (get().loading || get().saving || get().editing) return false;
      if (!get().config?.dirty) return true;
      set({saving: true, error: null, status: null});
      try {
        if(!await holdEditor())return false;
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
      if(!get().config || get().config?.readOnly || get().loading || get().saving)return;
      const expected=generation;
      if(!api.isTauriRuntime || (editorHeld && gateVerified && localEditCount===0)){commitLocalPatch(mutate,expected);return;}
      // The first edit waits for the native gate; keep subsequent inputs
      // responsive by projecting the queued intents into presentation state.
      // This projection is never submitted to native. Once the gate acknowledges,
      // replay the whole queue against the fresh native graph in one local commit.
      const projection=structuredClone(get().queuedMerged??get().config!.merged);
      mutate(projection);
      localEdits.push(mutate);
      ++localEditCount;
      set({editing:true,queuedMerged:projection});
      if(localEditCount!==1)return;
      void (async()=>{
        try {
          if(await holdEditor())commitLocalPatch(draft=>{
            for(const edit of localEdits)edit(draft);
          },expected);
        } catch(error) {set({error:message(error)});}
        finally {
          localEditCount=0;
          localEdits.length=0;
          set({editing:false,queuedMerged:undefined});
        }
      })();
    },
    applyTheme: (entry, customName) => stage(() => api.applyThemeEntry(entry, customName)),
    setBase: path => stage(() => api.setBaseImport(path)),
    setTheme: path => stage(() => api.setThemeImport(path)),
    async copyUser(path) {
      if(!get().config||get().loading||get().saving||get().editing)return false;
      set({saving:true,error:null});
      try {
        if(!await holdEditor())return false;
        const merged=structuredClone(get().config!.merged);
        const config=await enqueue(()=>api.copyToUser(path,merged));
        generation++;
        pendingPatch=false;
        set({config,sessionKey:generation,queuedMerged:undefined});
        return true;
      }catch(error){set({error:message(error)});return false;}
      finally{set({saving:false});}
    },
    restoreBackup: path => stage(() => api.restoreBackup(path)),
    async detectRuntime(path) {
      try {set({runtime: await api.detectRuntime(path)});}
      catch (error) {set({runtime: null, error: message(error)});}
    },
    setError: error => set({error}),
  };
});
