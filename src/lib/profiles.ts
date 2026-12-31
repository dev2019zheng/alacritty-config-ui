import { invoke } from "@tauri-apps/api/core";
import type { ConfigStateDto, EditorConfig } from "../types/config";

export const DEFAULT_PROFILE_ID = "system-default";
export type ProfileKind = "default" | "external" | "independent" | "shared";
export type ProfileStatus = "ready" | "readOnly" | "builtIn" | "missing" | "invalid" | "legacy";
export interface LaunchSettings { workingDirectory: string | null; shellProgram: string | null; shellArgs: string[]; env: Record<string,string> }
export interface Profile { id:string; name:string; description:string; kind:ProfileKind; rootPath:string|null; status:ProfileStatus; launchSettings:LaunchSettings }
export interface ProfileList { profiles:Profile[]; lastOpened:string|null; recentIds:string[]; manifestError:string|null; defaultCreatePath:string|null }
export interface ProfileSelection { profile:Profile; config:ConfigStateDto|null; builtin:EditorConfig|null }
export interface LaunchReview { profileId:string;binary:string;version:string;rootPath:string|null;arguments:string[];workingDirectory:string|null;shellProgram:string|null;shellArgs:string[];environmentKeys:string[];commandSources:string[];fingerprint:string }

export const listProfiles = () => invoke<ProfileList>("list_profiles");
export const selectProfile = (id:string) => invoke<ProfileSelection>("select_profile",{id});
export const createDefaultProfile = (path:string) => invoke<ProfileSelection>("create_default_profile",{path});
export const registerProfile = (name:string,description:string,path:string) => invoke<Profile>("register_profile",{name,description,path});
export const createProfile = (name:string,description:string,directory:string) => invoke<Profile>("create_profile",{name,description,directory});
export const duplicateProfile = (name:string,description:string,directory:string,sourcePath:string|null,shared=false) => invoke<Profile>("duplicate_profile",{name,description,directory,sourcePath,shared});
export const renameProfile = (id:string,name:string,description:string) => invoke<Profile>("rename_profile",{id,name,description});
export const relocateProfile = (id:string,path:string) => invoke<Profile>("relocate_profile",{id,path});
export const removeProfile = (id:string) => invoke<void>("remove_profile",{id});
export const exportProfile = (id:string,directory:string,includeEnv=false) => invoke<void>("export_profile",{id,directory,includeEnv});
export const importProfile = (name:string,sourceDirectory:string,directory:string) => invoke<Profile>("import_profile",{name,sourceDirectory,directory});
export const profileShells = () => invoke<string[]>("profile_shells");
export const updateProfileLaunchSettings = (id:string,settings:LaunchSettings) => invoke<Profile>("update_profile_launch_settings",{id,settings});
export const prepareProfileLaunch = (id:string,executable?:string) => invoke<LaunchReview>("prepare_profile_launch",{id,executable:executable??null});
export const launchProfile = (id:string,fingerprint:string,executable?:string) => invoke<number>("launch_profile",{id,executable:executable??null,fingerprint});
export const resolveProfileForPath = (path:string) => invoke<string|null>("resolve_profile_for_path",{path});
export const recoverProfileRegistry = () => invoke<string>("recover_profile_registry");
