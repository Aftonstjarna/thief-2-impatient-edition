pub struct OverlayFile {
    pub kpf_path: &'static str,
    pub bytes: &'static [u8],
}

pub static OVERLAY_SCRIPTS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "sq_scripts/T2_DiffFix.nut", bytes: include_bytes!("../assets/sq_scripts/T2_DiffFix.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Fixes.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Fixes.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Gen.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Gen.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_MissCommon.nut", bytes: include_bytes!("../assets/sq_scripts/T2_MissCommon.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss01_06.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss01_06.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss07_09.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss07_09.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss10_15.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss10_15.nut") },
    OverlayFile { kpf_path: "sq_scripts/T2_Miss16.nut", bytes: include_bytes!("../assets/sq_scripts/T2_Miss16.nut") },
];

pub static OVERLAY_DMLS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "dbmods/99_t2_water_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_water_fix.dml") },
    OverlayFile { kpf_path: "dbmods/99_t2_traps_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_traps_fix.dml") },
    OverlayFile { kpf_path: "dbmods/99_t2_compat_fix.dml", bytes: include_bytes!("../assets/dbmods/99_t2_compat_fix.dml") },
    OverlayFile { kpf_path: "dbmods/miss1.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss1.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss1.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss1.mis/95_undo_t1_ach.dml") },
    OverlayFile { kpf_path: "dbmods/miss2.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss2.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss4.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss4.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss5.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss5.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss6.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss6.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss6.mis/96_t2_eaves_rooms.dml", bytes: include_bytes!("../assets/dbmods/miss6.mis/96_t2_eaves_rooms.dml") },
    OverlayFile { kpf_path: "dbmods/miss7.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss7.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss8.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss8.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss9.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss9.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/95_undo_t1_ach.dml") },
    OverlayFile { kpf_path: "dbmods/miss10.mis/96_t2_water_opacity.dml", bytes: include_bytes!("../assets/dbmods/miss10.mis/96_t2_water_opacity.dml") },
    OverlayFile { kpf_path: "dbmods/miss11.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss11.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss11.mis/96_t2_sky_fix.dml", bytes: include_bytes!("../assets/dbmods/miss11.mis/96_t2_sky_fix.dml") },
    OverlayFile { kpf_path: "dbmods/miss12.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss12.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss13.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss13.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss14.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss14.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss15.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss15.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss16.mis/90_fix_diffdestr.dml", bytes: include_bytes!("../assets/dbmods/miss16.mis/90_fix_diffdestr.dml") },
    OverlayFile { kpf_path: "dbmods/miss16.mis/95_undo_t1_ach.dml", bytes: include_bytes!("../assets/dbmods/miss16.mis/95_undo_t1_ach.dml") },
];

pub static OVERLAY_MATERIALS: &[OverlayFile] = &[
    OverlayFile { kpf_path: "fam/WATERHW/blin.mtl", bytes: include_bytes!("../assets/fam/WATERHW/blin.mtl") },
    OverlayFile { kpf_path: "fam/WATERHW/blout.mtl", bytes: include_bytes!("../assets/fam/WATERHW/blout.mtl") },
];

pub static OVERLAY_META: &[OverlayFile] = &[
    OverlayFile { kpf_path: "fm.cfg", bytes: include_bytes!("../assets/meta/fm.cfg") },
    OverlayFile { kpf_path: "campaigninfo.json", bytes: include_bytes!("../assets/meta/campaigninfo.json") },
];

pub static STOCK_DARK_GAM_DML: &[u8] = include_bytes!("../assets/meta/stock_dark.gam.dml");

pub static T2WHEEL_DLL_NAME: &str = "t2wheel-windows-x86_64.dll";
pub static T2WHEEL_DLL_BYTES: &[u8] = include_bytes!("../assets/native/t2wheel-windows-x86_64.dll");

pub static T2WHEEL_MOD_KPF_NAME: &str = "t2wheel.kpf";
pub static T2WHEEL_MOD_FILES: &[OverlayFile] = &[
    OverlayFile {
        kpf_path: "modinfo.json",
        bytes: include_bytes!("../assets/t2wheel_mod/modinfo.json"),
    },
    OverlayFile {
        kpf_path: "miss_all.dml",
        bytes: include_bytes!("../assets/t2wheel_mod/miss_all.dml"),
    },
    OverlayFile {
        kpf_path: "sq_scripts/t2wheel_tp.nut",
        bytes: include_bytes!("../assets/t2wheel_mod/sq_scripts/t2wheel_tp.nut"),
    },
    OverlayFile {
        kpf_path: "mcm.rml",
        bytes: include_bytes!("../assets/t2wheel_mod/mcm.rml"),
    },
    OverlayFile {
        kpf_path: "mcm.lua",
        bytes: include_bytes!("../assets/t2wheel_mod/mcm.lua"),
    },
];

#[cfg(test)]
mod tests {
    use super::OVERLAY_SCRIPTS;
    use std::collections::HashSet;

    #[test]
    fn test_overlay_squirrel_class_inheritance_order() {
        let mut defined: HashSet<String> = HashSet::from(["SqRootScript".to_string()]);
        for script in OVERLAY_SCRIPTS {
            let txt = std::str::from_utf8(script.bytes).expect("valid UTF-8 overlay script");
            for (idx, line) in txt.lines().enumerate() {
                let trimmed = line.trim_start();
                let Some(rest) = trimmed.strip_prefix("class ") else {
                    continue;
                };
                let rest = rest.trim_start();
                let name_end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let cls = &rest[..name_end];
                if cls.is_empty() {
                    continue;
                }
                let after_name = rest[name_end..].trim_start();
                if let Some(after_ext) = after_name.strip_prefix("extends") {
                    if after_ext.starts_with(char::is_whitespace) {
                        let base_part = after_ext.trim_start();
                        let base_end = base_part
                            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .unwrap_or(base_part.len());
                        let base = &base_part[..base_end];
                        assert!(
                            defined.contains(base),
                            "{}:{}: class {} extends {} before {} is defined",
                            script.kpf_path,
                            idx + 1,
                            cls,
                            base,
                            base
                        );
                    }
                }
                defined.insert(cls.to_string());
            }
        }
    }

    #[test]
    fn test_trap_metaprop_uses_case_insensitive_scriptparams() {
        let fixes = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Fixes.nut")
            .expect("T2_Fixes.nut present");
        let txt = std::str::from_utf8(fixes.bytes).expect("valid UTF-8");
        let body_start = txt
            .find("class TrapMetaProp")
            .expect("TrapMetaProp class present");
        let body_end = txt[body_start..]
            .find("T2_CARRY_ITEMS")
            .map(|rel| body_start + rel)
            .unwrap_or(txt.len());
        let trap_body = &txt[body_start..body_end];

        assert!(!trap_body.contains("d[0] == 's'"));
        assert!(!trap_body.contains("op != 'a'"));
        assert!(trap_body.contains("d.slice(0, 1).tolower() == \"s\""));
        assert!(trap_body.contains("d.slice(0, 1).tolower()"));
        assert!(trap_body.contains("op != \"a\" && op != \"r\""));
    }

    #[test]
    fn test_meta_fm_cfg_omits_starting_mission() {
        let fm_cfg = super::OVERLAY_META
            .iter()
            .find(|f| f.kpf_path.eq_ignore_ascii_case("fm.cfg"))
            .expect("fm.cfg present in OVERLAY_META");
        let txt = std::str::from_utf8(fm_cfg.bytes).expect("valid UTF-8");
        for line in txt.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') {
                continue;
            }
            let key = trimmed.split_whitespace().next().unwrap_or("");
            assert!(
                !key.eq_ignore_ascii_case("starting_mission")
                    && !key.eq_ignore_ascii_case("starting_mission_id"),
                "assets/meta/fm.cfg must not set {}",
                key
            );
        }
        assert!(txt.contains("mission_map 1 2 4 5 6 7 9 8 10 11 14 15 12 13 16"));
    }

    #[test]
    fn test_t2wheel_dll_is_valid_pe_with_osm_exports() {
        let b = super::T2WHEEL_DLL_BYTES;
        assert!(b.len() > 0x100);
        assert_eq!(&b[0..2], b"MZ");
        let lfanew = u32::from_le_bytes([b[0x3c], b[0x3d], b[0x3e], b[0x3f]]) as usize;
        assert_eq!(&b[lfanew..lfanew + 4], b"PE\0\0");
        let machine = u16::from_le_bytes([b[lfanew + 4], b[lfanew + 5]]);
        assert_eq!(machine, 0x8664);
        assert!(b.windows(b"ScriptModuleInit".len()).any(|w| w == b"ScriptModuleInit"));
        assert!(b.windows(b"ScriptModuleTerm".len()).any(|w| w == b"ScriptModuleTerm"));
        assert!(b.windows(b"SmokeBomb".len()).any(|w| w == b"SmokeBomb"));
        assert!(b.windows(b"DisruptingBomb".len()).any(|w| w == b"DisruptingBomb"));
        assert!(b.windows(b"TrackingPotion".len()).any(|w| w == b"TrackingPotion"));
        assert!(b.windows(b"StrengthPotion".len()).any(|w| w == b"StrengthPotion"));
        assert!(b.windows(b"[T2Wheel] Hooked ActionWheel vtable".len()).any(|w| w == b"[T2Wheel] Hooked ActionWheel vtable"));
    }

    #[test]
    fn test_t2wheel_mod_registers_t2_and_tbp_entries() {
        let sync = super::T2WHEEL_MOD_FILES
            .iter()
            .find(|f| f.kpf_path == "sq_scripts/t2wheel_tp.nut")
            .expect("t2wheel_tp.nut present");
        let txt = std::str::from_utf8(sync.bytes).expect("valid UTF-8");
        for key in [
            "t2_vinearrow",
            "t2_flare",
            "t2_flashmine",
            "t2_invispotion",
            "t2_slowfall",
            "t2_scoutorb",
            "t2_frogegg",
            "t2_explosivecharge",
            "t2_healingfruit",
            "tbp_smokebomb",
            "tbp_disruption",
            "tbp_tracking",
            "tbp_strength",
        ] {
            let needle = format!("::TPWheelRegistry[\"{}\"]", key);
            assert!(txt.contains(&needle), "Missing {} in t2wheel_tp.nut", needle);
        }
        assert!(txt.contains("key = \"tp_smokebomb\""));
    }

    #[test]
    fn test_t2wheel_mod_includes_t2ie_mcm() {
        let rml = super::T2WHEEL_MOD_FILES
            .iter()
            .find(|f| f.kpf_path == "mcm.rml")
            .expect("mcm.rml present");
        let rml_txt = std::str::from_utf8(rml.bytes).expect("valid UTF-8");
        assert!(rml_txt.contains("src=\"mcm.lua\""));

        let lua = super::T2WHEEL_MOD_FILES
            .iter()
            .find(|f| f.kpf_path == "mcm.lua")
            .expect("mcm.lua present");
        let lua_txt = std::str::from_utf8(lua.bytes).expect("valid UTF-8");
        for needle in [
            "id = \"t2ie\"",
            "zoominsome",
            "zoomoutsome",
            "zoomoutfull",
        ] {
            assert!(lua_txt.contains(needle), "Missing {} in mcm.lua", needle);
        }
        assert!(
            !lua_txt.contains("t2ie_zoom_default_keys"),
            "mcm.lua should not include t2ie_zoom_default_keys"
        );

        let nut = super::T2WHEEL_MOD_FILES
            .iter()
            .find(|f| f.kpf_path == "sq_scripts/t2wheel_tp.nut")
            .expect("t2wheel_tp.nut present");
        let nut_txt = std::str::from_utf8(nut.bytes).expect("valid UTF-8");
        assert!(
            !nut_txt.contains("T2EyeZoomOverlay"),
            "t2wheel_tp.nut should not define T2EyeZoomOverlay"
        );
        assert!(
            !nut_txt.contains("SetKeyboardInputCapture"),
            "t2wheel_tp.nut should not capture keyboard input"
        );
    }

    #[test]
    fn test_t2_diff_fix_preserves_player_inventory() {
        let df = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_DiffFix.nut")
            .expect("T2_DiffFix.nut present");
        let txt = std::str::from_utf8(df.bytes).expect("valid UTF-8");
        for needle in [
            "function IsHeldByPlayer(oid, player)",
            "Object.Named(\"Player\")",
            "Link.AnyExist(\"Contains\", player, oid)",
            "IsHeldByPlayer(item[0], player)",
            "IsHeldByPlayer(oid, player)",
        ] {
            assert!(txt.contains(needle), "Missing {} in T2_DiffFix.nut", needle);
        }
    }

    #[test]
    fn test_t2_gen_registers_tp_wheel_entries() {
        let gen = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Gen.nut")
            .expect("T2_Gen.nut present");
        let txt = std::str::from_utf8(gen.bytes).expect("valid UTF-8");
        for key in [
            "t2_vinearrow",
            "t2_flare",
            "t2_flashmine",
            "t2_invispotion",
            "t2_slowfall",
            "t2_scoutorb",
            "t2_frogegg",
            "t2_explosivecharge",
            "t2_healingfruit",
        ] {
            let needle = format!("::TPWheelRegistry[\"{}\"]", key);
            assert!(txt.contains(&needle), "Missing {}", needle);
        }
    }

    #[test]
    fn test_t2_gen_invisipotion_matches_retail_gen_osm() {
        let gen = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Gen.nut")
            .expect("T2_Gen.nut present");
        let txt = std::str::from_utf8(gen.bytes).expect("valid UTF-8");
        for needle in [
            "Property.SetSimple(self, \"INVISIBLE\", -1)",
            "Property.SetSimple(self, \"INVISIBLE\", 0)",
            "\"Last update time\"",
            "\"Level\"",
            "\"Light rating\"",
            "\"Movement rating\"",
            "\"Exposure rating\"",
            "Link.DestroyMany(\"~AIAttack\", self, 0)",
        ] {
            assert!(txt.contains(needle), "Missing {} in T2_Gen.nut", needle);
        }
        assert!(
            !txt.contains("T2ConsumeStack"),
            "T2_Gen.nut must rely on engine UseAmmo (InvAction 0x52/0x43) instead of T2ConsumeStack"
        );
    }

    #[test]
    fn test_torchlever_dml_and_rotate_lever_script_fixes() {
        let traps = super::OVERLAY_DMLS
            .iter()
            .find(|f| f.kpf_path == "dbmods/99_t2_traps_fix.dml")
            .expect("99_t2_traps_fix.dml present");
        let traps_txt = std::str::from_utf8(traps.bytes).expect("valid UTF-8");
        assert!(traps_txt.contains("+ObjProp \"TorchLever\" \"Scripts\""));
        assert!(!traps_txt.contains("\nObjProp \"TorchLever\" \"Scripts\""));
        assert!(traps_txt.contains("\"Script 0\" \"T2RotateLever\""));
        assert!(traps_txt.contains("\"Don't Inherit\" TRUE"));

        let gen = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Gen.nut")
            .expect("T2_Gen.nut present");
        let gen_txt = std::str::from_utf8(gen.bytes).expect("valid UTF-8");
        assert!(
            !gen_txt.contains("\"StTweqRot\""),
            "T2_Gen.nut must use StTweqRotate instead of truncated StTweqRot"
        );
        assert!(gen_txt.contains("function StateIsOn(oid, prop)"));
        assert!(gen_txt.contains("StTweqRotate"));
        assert!(gen_txt.contains("PostMessage(dst, turnOn ? \"GoForward\" : \"GoBackward\");"));
    }

    #[test]
    fn test_gas_flame_fix_wired_in_dml_and_script() {
        let compat = super::OVERLAY_DMLS
            .iter()
            .find(|f| f.kpf_path == "dbmods/99_t2_compat_fix.dml")
            .expect("99_t2_compat_fix.dml present");
        let compat_txt = std::str::from_utf8(compat.bytes).expect("valid UTF-8");
        assert!(compat_txt.contains("+ObjProp \"GasFlame\" \"Scripts\""));
        assert!(!compat_txt.contains("\nObjProp \"GasFlame\" \"Scripts\""));
        assert!(compat_txt.contains("\"Script 0\" \"T2GasFlameFix\""));
        assert!(compat_txt.contains("\"Don't Inherit\" FALSE"));

        let fixes = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Fixes.nut")
            .expect("T2_Fixes.nut present");
        let fixes_txt = std::str::from_utf8(fixes.bytes).expect("valid UTF-8");
        for needle in [
            "class T2GasFlameFix extends SqRootScript",
            "\"TorchFlameYellow\"",
            "\"ND-flameprtB\"",
            "Property.CopyFrom(self, \"PGLaunchInfo\", arch);",
            "Property.CopyFrom(self, \"ParticleGroup\", arch);",
        ] {
            assert!(fixes_txt.contains(needle), "Missing {} in T2_Fixes.nut", needle);
        }
    }

    #[test]
    fn test_moss_lump_fix_wired_in_dml_and_script() {
        let compat = super::OVERLAY_DMLS
            .iter()
            .find(|f| f.kpf_path == "dbmods/99_t2_compat_fix.dml")
            .expect("99_t2_compat_fix.dml present");
        let compat_txt = std::str::from_utf8(compat.bytes).expect("valid UTF-8");
        assert!(compat_txt.contains("ObjProp \"mosslump\" \"Scripts\""));
        assert!(compat_txt.contains("ObjProp \"mosspad\" \"Scripts\""));
        assert!(compat_txt.contains("\"Script 0\" \"T2MossLump\""));

        let fixes = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Fixes.nut")
            .expect("T2_Fixes.nut present");
        let fixes_txt = std::str::from_utf8(fixes.bytes).expect("valid UTF-8");
        for needle in [
            "class T2MossLump extends SqRootScript",
            "ePhysScriptMsgType.kFellAsleepMsg",
            "Object.Named(\"Mosslauncher\")",
            "Property.CopyFrom(launcher, \"CfgTweqEmit\", self);",
            "Property.CopyFrom(launcher, \"StTweqEmit\", self);",
            "eTweqType.kTweqTypeEmitter",
            "\"Remove on Sleep\"",
            "vector(0.0, 0.0, -2.0)",
        ] {
            assert!(fixes_txt.contains(needle), "Missing {} in T2_Fixes.nut", needle);
        }
    }

    #[test]
    fn test_worker_bot_scripts_match_retail_gen_osm() {
        let gen = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Gen.nut")
            .expect("T2_Gen.nut present");
        let gen_txt = std::str::from_utf8(gen.bytes).expect("valid UTF-8");
        for needle in [
            "level <= eAIScriptAlertLevel.kLowAlert && oldLevel > eAIScriptAlertLevel.kLowAlert",
            "Property.Remove(self, \"AI_AlertCap\");",
            "SetOneShotTimer(\"Uncap\", 1.0);",
            "AI.MakeGotoObjLoc(self, nm, 1, 1);",
        ] {
            assert!(gen_txt.contains(needle), "Missing {} in T2_Gen.nut", needle);
        }
        assert!(
            !gen_txt.contains("AI.SetMinimumAlert(self, moderate)"),
            "NoticesPlayerBumps must not stamp AI_AlertCap via SetMinimumAlert"
        );
        assert!(
            !gen_txt.contains("AI.SetMinimumAlert(self, 1)"),
            "ReactsNoisemakers must not stamp AI_AlertCap via SetMinimumAlert"
        );
    }

    #[test]
    fn test_miss8_courier_locks_note_on_begin_script() {
        let m79 = OVERLAY_SCRIPTS
            .iter()
            .find(|s| s.kpf_path == "sq_scripts/T2_Miss07_09.nut")
            .expect("T2_Miss07_09.nut present");
        let txt = std::str::from_utf8(m79.bytes).expect("valid UTF-8");
        let start = txt
            .find("class Courier extends Conspirator")
            .expect("Courier class present");
        let end = txt[start..]
            .find("class Moseley extends Conspirator")
            .expect("Moseley class follows Courier");
        let courier_block = &txt[start..start + end];
        assert!(
            courier_block.contains("function OnBeginScript()"),
            "Courier must lock TheNote in OnBeginScript"
        );
        assert!(
            courier_block.contains("LockNoteIfAlive();"),
            "Courier must call LockNoteIfAlive()"
        );
        assert!(
            !courier_block.contains("function OnSim()"),
            "Courier must not gate LockNoteIfAlive on OnSim"
        );
    }
}
